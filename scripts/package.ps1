<#
.SYNOPSIS
    构建 View（release），打成便携 zip 包，并在找到 Inno Setup / Windows SDK 时生成安装包与 MSIX。

.DESCRIPTION
    输出：
      dist\View-v<版本>-windows-x64.zip                   便携版（view.exe + README.md）
      dist\View-v<版本>-windows-x64.zip.sha256
      dist\View-v<版本>-windows-x64-setup.exe             安装包（需要 Inno Setup 6）
      dist\View-v<版本>-windows-x64-setup.exe.sha256
      dist\View-v<版本>-windows-x64-unsigned.msix         MSIX 应用包（需要 Windows SDK MakeAppx.exe）
      dist\View-v<版本>-windows-x64-unsigned.msix.sha256
      dist\View-v<版本>-windows-x64.msix                  已签名 MSIX（传入 -CertificateThumbprint）
      dist\View-v<版本>-windows-x64.msix.sha256

.PARAMETER Version
    覆盖版本标签；默认读取 Cargo.toml [package] 的 version。

.PARAMETER Online
    跳过离线尝试，直接允许 Cargo 联网（CI 使用）。

.PARAMETER SkipBuild
    不重新编译，直接复用已有的 target\release\view.exe。

.PARAMETER Iscc
    ISCC.exe 路径；默认自动在 PATH 和常见安装目录（含当前用户安装）中查找。

.PARAMETER SkipInstaller
    不生成 Inno 安装包。

.PARAMETER SkipMsix
    不生成 MSIX 应用包。

.PARAMETER CertificateThumbprint
    用于给 MSIX 签名的当前用户代码签名证书指纹（40 位十六进制）；不传则生成未签名包。

.EXAMPLE
    .\scripts\package.ps1
    .\scripts\package.ps1 -Version 0.2.0
    .\scripts\package.ps1 -SkipBuild -Iscc "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    .\scripts\package.ps1 -CertificateThumbprint 0123456789ABCDEF0123456789ABCDEF01234567
#>
[CmdletBinding()]
param(
    [string]$Version,
    [string]$Iscc,
    [switch]$Online,
    [switch]$SkipBuild,
    [switch]$SkipInstaller,
    [switch]$SkipMsix,
    [ValidatePattern('^[a-fA-F0-9]{40}$')][string]$CertificateThumbprint
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

function Find-Iscc {
    param([string]$Explicit)
    if ($Explicit) {
        if (Test-Path -LiteralPath $Explicit) { return (Resolve-Path -LiteralPath $Explicit).Path }
        $cmd = Get-Command $Explicit -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }
        throw "找不到指定的 ISCC：$Explicit"
    }
    $cmd = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $candidates = @()
    if ($env:LOCALAPPDATA) { $candidates += Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe' }
    if (${env:ProgramFiles(x86)}) { $candidates += Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }
    if ($env:ProgramFiles) { $candidates += Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe' }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) { return $candidate }
    }
    return $null
}

function Find-MakeAppx {
    try {
        $kits = Get-ItemPropertyValue 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' KitsRoot10 -ErrorAction Stop
    } catch {
        return $null
    }
    if (-not $kits) { return $null }
    $packer = Get-ChildItem (Join-Path $kits 'bin\*\x64\makeappx.exe') -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
    if ($packer) { return $packer.FullName }
    return $null
}

function Invoke-Native {
    # Cargo / ISCC 会向 stderr 写进度；临时放宽 ErrorActionPreference，
    # 只依据退出码判断成败，避免宿主重定向 stderr 时误中断脚本。
    param([scriptblock]$Command)
    $previousErrorAction = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Command 2>&1 | Out-Host
        return $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previousErrorAction
    }
}

Push-Location $root
try {
    if (-not $Version) {
        $cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw -Encoding UTF8
        $Version = [regex]::Match($cargoToml, '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"').Groups[1].Value
    }
    if (-not $Version) {
        throw '无法从 Cargo.toml 读取版本号，请使用 -Version 指定。'
    }
    Write-Host "==> 打包 View v$Version" -ForegroundColor Cyan

    if (-not $SkipBuild) {
        if ($Online) {
            Write-Host '==> cargo build --release --locked'
            $buildExit = Invoke-Native { cargo build --release --locked }
        } else {
            Write-Host '==> cargo build --release --locked --offline'
            $buildExit = Invoke-Native { cargo build --release --locked --offline }
            if ($buildExit -ne 0) {
                Write-Host '离线构建失败，改为联网构建：cargo build --release --locked' -ForegroundColor Yellow
                $buildExit = Invoke-Native { cargo build --release --locked }
            }
        }
        if ($buildExit -ne 0) {
            throw "cargo build 失败（exit code $buildExit）"
        }
    }

    $exe = Join-Path $root 'target\release\view.exe'
    if (-not (Test-Path $exe)) {
        throw "找不到 $exe，请先构建（去掉 -SkipBuild）。"
    }

    $name = "View-v$Version-windows-x64"
    $dist = Join-Path $root 'dist'
    if (-not (Test-Path $dist)) { New-Item -ItemType Directory -Force -Path $dist | Out-Null }

    # --- 便携 zip -----------------------------------------------------------
    $stage = Join-Path $dist $name
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Copy-Item $exe (Join-Path $stage 'view.exe')
    Copy-Item (Join-Path $root 'README.md') (Join-Path $stage 'README.md')

    $zip = Join-Path $dist "$name.zip"
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal
    Remove-Item $stage -Recurse -Force

    $hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$zip.sha256", "$hash  $name.zip`n")
    $size = [math]::Round((Get-Item $zip).Length / 1MB, 2)

    # --- Inno Setup 安装包 --------------------------------------------------
    $setup = $null
    if (-not $SkipInstaller) {
        $isccExe = Find-Iscc -Explicit $Iscc
        if (-not $isccExe) {
            Write-Warning '未找到 Inno Setup（ISCC.exe），跳过安装包生成。可安装 Inno Setup 6，或用 -Iscc 指定 ISCC.exe；不需要安装包时可加 -SkipInstaller。'
        } else {
            $iss = Join-Path $root 'installer\View.iss'
            if (-not (Test-Path $iss)) { throw "找不到安装脚本：$iss" }
            $setupName = "$name-setup"
            $setup = Join-Path $dist "$setupName.exe"
            if (Test-Path $setup) { Remove-Item $setup -Force }
            Write-Host "==> 生成安装包（$isccExe）"
            $isccExit = Invoke-Native { & $isccExe "/DAppVersion=$Version" $iss }
            if ($isccExit -ne 0) {
                throw "ISCC 编译安装包失败（exit code $isccExit）"
            }
            if (-not (Test-Path $setup)) {
                throw "ISCC 未生成预期的安装包：$setup"
            }
            $setupHash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant()
            [System.IO.File]::WriteAllText("$setup.sha256", "$setupHash  $setupName.exe`n")
            $setupSize = [math]::Round((Get-Item $setup).Length / 1MB, 2)
        }
    }

    # --- MSIX 应用包 --------------------------------------------------------
    $msix = $null
    if (-not $SkipMsix) {
        if (-not (Find-MakeAppx)) {
            Write-Warning '未找到 Windows SDK（makeappx.exe），跳过 MSIX 生成。可安装 Windows SDK，或去掉 -SkipMsix；不需要 MSIX 时可加 -SkipMsix。'
        } else {
            $msixScript = Join-Path $root 'scripts\msix.ps1'
            if (-not (Test-Path $msixScript)) { throw "找不到 MSIX 打包脚本：$msixScript" }
            Write-Host '==> 生成 MSIX 应用包'
            $msixArgs = @{ SkipBuild = $true; Version = $Version }
            if ($CertificateThumbprint) { $msixArgs.CertificateThumbprint = $CertificateThumbprint }
            & $msixScript @msixArgs
            $msixName = if ($CertificateThumbprint) { "$name.msix" } else { "$name-unsigned.msix" }
            $msix = Join-Path $dist $msixName
            if (-not (Test-Path $msix)) { throw "MSIX 未生成预期的应用包：$msix" }
            $msixHash = (Get-FileHash $msix -Algorithm SHA256).Hash.ToLowerInvariant()
            $msixSize = [math]::Round((Get-Item $msix).Length / 1MB, 2)
        }
    }

    Write-Host ''
    Write-Host "打包完成：$zip（$size MB）" -ForegroundColor Green
    Write-Host "SHA-256：$hash"
    Write-Host "校验文件：$zip.sha256"
    if ($setup) {
        Write-Host "安装包：$setup（$setupSize MB）" -ForegroundColor Green
        Write-Host "SHA-256：$setupHash"
        Write-Host "校验文件：$setup.sha256"
    }
    if ($msix) {
        Write-Host "MSIX：$msix（$msixSize MB）" -ForegroundColor Green
        Write-Host "SHA-256：$msixHash"
        Write-Host "校验文件：$msix.sha256"
    }
} finally {
    Pop-Location
}
