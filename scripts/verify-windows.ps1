#Requires -Version 5.1
<#
.SYNOPSIS
    Run the GLYPH Windows verification procedure on a real Windows 10/11 x64
    machine and report pass/fail for each smoke check.

.DESCRIPTION
    Verifies the packaged application end-to-end in headless smoke modes:
    startup, image import, Flow execution, export, GPU adapter probe and (when
    FFmpeg is present) video import. A Linux build or a cross-compile does NOT
    satisfy this check; run it on Windows with a desktop session.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\verify-windows.ps1
    powershell -ExecutionPolicy Bypass -File scripts\verify-windows.ps1 -Exe .\dist\glyph-0.1.0-windows-x64\glyph.exe
#>
param(
    [string]$Exe = '',
    [string]$Toolchain = 'msvc'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Exe) {
    $Exe = Join-Path $root "target\$Toolchain\release\glyph.exe"
}
if (-not (Test-Path $Exe)) { throw "glyph.exe not found: $Exe (build it first)" }
if ($env:OS -notmatch 'Windows') { throw 'This verification script must be run on Windows.' }

$work = Join-Path $env:TEMP ("glyph-verify-" + [guid]::NewGuid().ToString('N'))
$data = Join-Path $work 'data'
New-Item -ItemType Directory -Path $data | Out-Null
$results = New-Object System.Collections.Generic.List[object]

function Add-Result([string]$Name, [bool]$Ok, [string]$Detail) {
    $results.Add([pscustomobject]@{ Check = $Name; Passed = $Ok; Detail = $Detail })
    $tag = if ($Ok) { 'PASS' } else { 'FAIL' }
    Write-Host ("[{0}] {1}: {2}" -f $tag, $Name, $Detail)
}

function Invoke-Smoke([string]$Name, [string[]]$Arguments, [int]$TimeoutSec = 60) {
    # Start-Process joins ArgumentList into one command-line string; quote paths
    # containing spaces so temp/user profile directories remain valid arguments.
    $quotedArguments = @($Arguments | ForEach-Object {
        if ($_ -match '\s') { '"' + $_.Replace('"', '\\"') + '"' } else { $_ }
    })
    $p = Start-Process -FilePath $Exe -ArgumentList $quotedArguments -PassThru -WindowStyle Minimized
    if (-not $p.WaitForExit($TimeoutSec * 1000)) {
        try { $p.Kill() } catch {}
        Add-Result $Name $false "timed out after $TimeoutSec s"
        return $null
    }
    Add-Result $Name ($p.ExitCode -eq 0) "exit code $($p.ExitCode)"
    return $p.ExitCode
}

try {
    # Create a 320x240 test image with System.Drawing.
    Add-Type -AssemblyName System.Drawing
    $img = Join-Path $work 'card.png'
    $bmp = New-Object System.Drawing.Bitmap 320, 240
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.Point 0, 0),
        (New-Object System.Drawing.Point 320, 240),
        [System.Drawing.Color]::OrangeRed, [System.Drawing.Color]::DeepSkyBlue)
    $g.FillRectangle($brush, 0, 0, 320, 240)
    $g.Dispose()
    $bmp.Save($img, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()

    Invoke-Smoke 'startup' @('--data-dir', $data, '--smoke-ms', '1500')
    Invoke-Smoke 'image_import' @('--data-dir', $data, '--smoke-ms', '1500', '--image', $img)

    $outPng = Join-Path $work 'export.png'
    Invoke-Smoke 'export_png' @('--data-dir', $data, '--smoke-ms', '4000', '--image', $img, '--export', $outPng) 90
    if (Test-Path $outPng) {
        $size = (Get-Item $outPng).Length
        Add-Result 'export_png_file' ($size -gt 1024) "$size bytes written"
    } else {
        Add-Result 'export_png_file' $false 'output file missing'
    }

    Invoke-Smoke 'flow_run' @('--data-dir', $data, '--smoke-ms', '2500', '--flow')

    $gpuOut = & $Exe --gpu --data-dir (Join-Path $work 'gpu-data') --smoke-ms 1500 2>&1
    $gpuText = ($gpuOut | Out-String)
    Add-Result 'gpu_probe' ($gpuText -match 'GPU post: (Vulkan|Direct3D 12)') `
        (($gpuText -split "`n" | Where-Object { $_ -match '\[glyph\]' } | Select-Object -First 1) -replace '^\s+|\s+$', '')

    $ffmpeg = Join-Path $root '.tools\ffmpeg\bin\ffmpeg.exe'
    $exeDirFfmpeg = Join-Path (Split-Path -Parent $Exe) 'ffmpeg\ffmpeg.exe'
    if (Test-Path $ffmpeg) { $ff = $ffmpeg } elseif (Test-Path $exeDirFfmpeg) { $ff = $exeDirFfmpeg } else { $ff = $null }
    if ($ff) {
        $clip = Join-Path $work 'clip.mp4'
        & $ff -y -f lavfi -i 'testsrc=size=160x120:rate=12:duration=1' -pix_fmt yuv420p $clip 2>$null
        Invoke-Smoke 'video_import' @('--data-dir', $data, '--smoke-ms', '4000', '--video', $clip) 90
    } else {
        Add-Result 'video_import' $false 'ffmpeg.exe not found next to the exe or in .tools'
    }
} finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}

$failed = @($results | Where-Object { -not $_.Passed }).Count
$results | Format-Table -AutoSize | Out-String | Write-Host
Write-Host ("{0}/{1} checks passed" -f ($results.Count - $failed), $results.Count)
if ($failed -gt 0) { exit 1 }
