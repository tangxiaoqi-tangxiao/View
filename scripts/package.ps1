<#
.SYNOPSIS
    构建 View（release）并打成可分发的 zip 包。

.DESCRIPTION
    输出：
      dist\View-v<版本>-windows-x64.zip
      dist\View-v<版本>-windows-x64.zip.sha256
    zip 内包含 view.exe 与 README.md。

.PARAMETER Version
    覆盖版本标签；默认读取 Cargo.toml [package] 的 version。

.PARAMETER Online
    跳过离线尝试，直接允许 Cargo 联网（CI 使用）。

.PARAMETER SkipBuild
    不重新编译，直接复用已有的 target\release\view.exe。

.EXAMPLE
    .\scripts\package.ps1
    .\scripts\package.ps1 -Version 0.2.0
#>
[CmdletBinding()]
param(
    [string]$Version,
    [switch]$Online,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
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
        # Cargo 把进度写到 stderr；临时放宽 ErrorActionPreference，只依据
        # $LASTEXITCODE 判断构建是否成功（避免宿主重定向 stderr 时误中断）。
        $previousErrorAction = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            if ($Online) {
                Write-Host '==> cargo build --release --locked'
                & cargo build --release --locked
            } else {
                Write-Host '==> cargo build --release --locked --offline'
                & cargo build --release --locked --offline
                if ($LASTEXITCODE -ne 0) {
                    Write-Host '离线构建失败，改为联网构建：cargo build --release --locked' -ForegroundColor Yellow
                    & cargo build --release --locked
                }
            }
            $buildExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $previousErrorAction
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

    Write-Host ''
    Write-Host "打包完成：$zip（$size MB）" -ForegroundColor Green
    Write-Host "SHA-256：$hash"
    Write-Host "校验文件：$zip.sha256"
} finally {
    Pop-Location
}
