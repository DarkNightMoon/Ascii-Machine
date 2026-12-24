#Requires -Version 5.1
<#
.SYNOPSIS
    Build GLYPH for Windows 10/11 x64 and optionally package a release archive.

.DESCRIPTION
    Runs format check, lint, tests and the release build for the desktop
    binary, then optionally calls package-windows.ps1.

    FFmpeg (ffmpeg.exe) is not built by Cargo. Place a Windows x64 build at
    .tools\ffmpeg\bin\ffmpeg.exe before packaging (see docs/RELEASE.md).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Package
#>
param(
    [ValidateSet('msvc', 'gnu')]
    [string]$Toolchain = 'msvc',
    [switch]$SkipTests,
    [switch]$Package
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if ($Toolchain -eq 'gnu') {
    $target = 'x86_64-pc-windows-gnu'
} else {
    $target = 'x86_64-pc-windows-msvc'
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo was not found. Install the Rust toolchain from https://rustup.rs and reopen the shell.'
}
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    throw 'rustup was not found. Install the Rust toolchain from https://rustup.rs and reopen the shell.'
}

rustup target add $target
if ($LASTEXITCODE -ne 0) { throw "rustup target add $target failed" }

if (-not $SkipTests) {
    cargo fmt --check
    if ($LASTEXITCODE -ne 0) { throw 'cargo fmt --check failed' }
    cargo clippy -j 2 --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'cargo clippy failed' }
    cargo test -j 2 --workspace
    if ($LASTEXITCODE -ne 0) { throw 'cargo test failed' }
}

cargo build --release --locked --target $target -p glyph-desktop
if ($LASTEXITCODE -ne 0) { throw "cargo build --release --target $target failed" }

$exe = Join-Path $root "target\$target\release\glyph.exe"
if (-not (Test-Path $exe)) { throw "expected binary not found: $exe" }
Write-Host "Built $exe"

if (-not (Test-Path (Join-Path $root '.tools\ffmpeg\bin\ffmpeg.exe'))) {
    Write-Warning 'ffmpeg.exe missing at .tools\ffmpeg\bin\ffmpeg.exe; video import and MP4/WebM export will report MEDIA_FFMPEG_MISSING until it is added.'
}

if ($Package) {
    & (Join-Path $PSScriptRoot 'package-windows.ps1') -Toolchain $Toolchain
    if ($LASTEXITCODE -ne 0) { throw 'package-windows.ps1 failed' }
}
