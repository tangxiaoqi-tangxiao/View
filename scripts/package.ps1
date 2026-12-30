<#
.SYNOPSIS
    构建 View（release），打成便携 zip 包，并在找到 Inno Setup 时生成安装包。

.DESCRIPTION
    输出：
      dist\View-v<版本>-windows-x64.zip                   便携版（view.exe + README.md）
      dist\View-v<版本>-windows-x64.zip.sha256
      dist\View-v<版本>-windows-x64-setup.exe             安装包（需要 Inno Setup 6）
      dist\View-v<版本>-windows-x64-setup.exe.sha256

.PARAMETER Version
    覆盖版本标签；默认读取 Cargo.toml [package] 的 version。

.PARAMETER Online
    跳过离线尝试，直接允许 Cargo 联网（CI 使用）。

.PARAMETER SkipBuild
    不重新编译，直接复用已有的 target\release\view.exe。

.PARAMETER Iscc
    ISCC.exe 路径；默认自动在 PATH 和常见安装目录（含当前用户安装）中查找。

.PARAMETER SkipInstaller
    只生成 zip 便携包，不生成安装包。

.EXAMPLE
    .\scripts\package.ps1
    .\scripts\package.ps1 -Version 0.2.0
    .\scripts\package.ps1 -SkipBuild -Iscc "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
#>
[CmdletBinding()]
param(
    [string]$Version,
    [string]$Iscc,
    [switch]$Online,
    [switch]$SkipBuild,
    [switch]$SkipInstaller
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

    Write-Host ''
    Write-Host "打包完成：$zip（$size MB）" -ForegroundColor Green
    Write-Host "SHA-256：$hash"
    Write-Host "校验文件：$zip.sha256"
    if ($setup) {
        Write-Host "安装包：$setup（$setupSize MB）" -ForegroundColor Green
        Write-Host "SHA-256：$setupHash"
        Write-Host "校验文件：$setup.sha256"
    }
} finally {
    Pop-Location
}
