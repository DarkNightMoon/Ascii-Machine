#Requires -Version 5.1
<#
.SYNOPSIS
    Assemble the Windows x64 release archive for GLYPH and, when NSIS is
    installed, compile the installer.
.DESCRIPTION
    Creates dist\glyph-<version>-windows-x64\ containing glyph.exe, bundled
    FFmpeg and its applicable licence notices, README, Apache licence and icon,
    then zips it and writes a SHA-256 checksum. When makensis is on PATH it
    also builds the installer from scripts\installer.nsi.
#>
param(
    [ValidateSet('msvc', 'gnu')]
    [string]$Toolchain = 'msvc'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$target = if ($Toolchain -eq 'gnu') { 'x86_64-pc-windows-gnu' } else { 'x86_64-pc-windows-msvc' }
$built = Join-Path $root "target\$target\release\glyph.exe"
if (-not (Test-Path $built)) { throw "glyph.exe not found at $built; run scripts\build-windows.ps1 first." }
$cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw
if ($cargoToml -notmatch '(?m)^\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"') { throw 'Could not read the workspace version from Cargo.toml' }
$version = $Matches[1]
$name = "glyph-$version-windows-x64"
$stage = Join-Path $root "dist\$name"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage 'ffmpeg') | Out-Null
Copy-Item $built (Join-Path $stage 'glyph.exe')
Copy-Item (Join-Path $root 'README.md') (Join-Path $stage 'README.md')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $stage 'LICENSE')
Copy-Item (Join-Path $root 'assets\icons\glyph.ico') (Join-Path $stage 'glyph.ico')

$ffmpegRoot = Join-Path $root '.tools\ffmpeg'
$ffmpeg = Join-Path $ffmpegRoot 'bin\ffmpeg.exe'
if (Test-Path $ffmpeg) {
    $legalFiles = @(Get-ChildItem -Path $ffmpegRoot -Recurse -File | Where-Object { $_.Name -match '^(LICENSE|COPYING)(\.|$|[-_])' })
    if ($legalFiles.Count -eq 0) {
        throw "FFmpeg is present at $ffmpeg but no LICENSE*/COPYING* file was found under $ffmpegRoot. Add the licence files supplied with this exact FFmpeg build before packaging."
    }
    Copy-Item $ffmpeg (Join-Path $stage 'ffmpeg\ffmpeg.exe')
    $probe = Join-Path $ffmpegRoot 'bin\ffprobe.exe'
    if (Test-Path $probe) { Copy-Item $probe (Join-Path $stage 'ffmpeg\ffprobe.exe') }
    $licenseDir = Join-Path $stage 'ffmpeg\licenses'
    New-Item -ItemType Directory -Path $licenseDir | Out-Null
    foreach ($legalFile in $legalFiles) { Copy-Item $legalFile.FullName (Join-Path $licenseDir $legalFile.Name) }
} else {
    Write-Warning 'ffmpeg.exe missing from .tools\ffmpeg\bin; the archive will ship without FFmpeg.'
}

$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLower()
"$hash  $name.zip" | Set-Content (Join-Path $root "dist\$name.zip.sha256") -Encoding ASCII
Write-Host "Packaged $zip"
Write-Host "SHA-256 $hash"

$nsis = Get-Command makensis -ErrorAction SilentlyContinue
if ($nsis) {
    Push-Location $root
    try {
        & makensis "/DVERSION=$version" 'scripts\installer.nsi'
        if ($LASTEXITCODE -ne 0) { throw 'makensis failed' }
    } finally { Pop-Location }
    $setup = Join-Path $root "dist\glyph-$version-setup.exe"
    if (Test-Path $setup) {
        $setupHash = (Get-FileHash -Algorithm SHA256 -Path $setup).Hash.ToLower()
        "$setupHash  glyph-$version-setup.exe" | Set-Content (Join-Path $root "dist\glyph-$version-setup.exe.sha256") -Encoding ASCII
        Write-Host "Installer $setup"
        Write-Host "SHA-256 $setupHash"
    }
} else {
    Write-Host 'makensis not found; skipped installer. Install NSIS 3.x to build glyph-<version>-setup.exe.'
}
