# Build the same release binary used by the portable and Inno packages.
[CmdletBinding()]
param(
    [switch]$Register,
    [switch]$SkipBuild,
    [string]$Version,
    [ValidatePattern('^[a-fA-F0-9]{40}$')][string]$CertificateThumbprint
)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $kits = Get-ItemPropertyValue 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' KitsRoot10 -ErrorAction SilentlyContinue
    $packer = if ($kits) {
        Get-ChildItem "$kits\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending | Select-Object -First 1
    }
    if (!$packer) { throw 'Windows SDK MakeAppx.exe not found' }
    if (!$Version) {
        $Version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    }
    if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected major.minor.patch' }
    if (!$SkipBuild) {
        cargo build --offline --locked --release
        if ($LASTEXITCODE) { throw 'View build failed' }
    }
    $name = "View-v$Version-windows-x64"
    $stage = "dist\msix\$name"
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -Force -ItemType Directory $stage | Out-Null
    $stage = (Resolve-Path $stage).Path
    Copy-Item target\release\view.exe,assets\icon.png $stage
    [xml]$manifest = Get-Content msix\AppxManifest.xml -Raw
    $manifest.Package.Identity.Version = "$Version.0"
    if ($CertificateThumbprint) {
        $cert = Get-Item "Cert:\CurrentUser\My\$CertificateThumbprint"
        $manifest.Package.Identity.Publisher = $cert.Subject
    }
    $manifest.Save("$stage\AppxManifest.xml")
    $out = Join-Path (Resolve-Path dist) "$name.msix"
    if (!$CertificateThumbprint) { $out = $out.Replace('.msix','-unsigned.msix') }
    if (Test-Path $out) { Remove-Item $out -Force }
    & $packer.FullName pack /o /d $stage /p $out
    if ($LASTEXITCODE) { throw 'MSIX packaging failed' }
    if (-not (Test-Path $out)) { throw "MSIX 未生成：$out" }
    if ($CertificateThumbprint) {
        & (Join-Path $packer.DirectoryName 'signtool.exe') sign /sha1 $CertificateThumbprint /fd SHA256 $out
        if ($LASTEXITCODE) { throw 'MSIX signing failed' }
    }
    $hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$out.sha256", "$hash  $(Split-Path $out -Leaf)`n")
    if ($Register) { Add-AppxPackage -Register "$stage\AppxManifest.xml" }
    Write-Host "MSIX：$out"
    Write-Host "SHA-256：$hash"
} finally {
    Pop-Location
}
