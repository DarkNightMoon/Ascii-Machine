# Releasing GLYPH for Windows

The release version is the workspace version in `Cargo.toml` (`[workspace.package] version`, currently `0.1.0`). Every crate inherits it; the scripts read it from `Cargo.toml`. Bump it in one place, update `CHANGELOG.md`, commit, then run the steps below on a Windows 10/11 x64 machine with a desktop session.

> Status: the scripts in `scripts/` were written and reviewed on Linux but have not been executed on Windows in this workspace (no PowerShell, NSIS or Windows linker here). Treat the first Windows run as the validation of the scripts themselves. See `BLOCKERS.md`.

## One-command build and package

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Package
```

`build-windows.ps1` (params: `-Toolchain msvc|gnu`, default `msvc`; `-SkipTests`; `-Package`):

1. `rustup target add x86_64-pc-windows-msvc` (or `-gnu`) if missing.
2. `cargo fmt --check`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`, `cargo test -j 2 --workspace` (skipped with `-SkipTests`; the script stops on the first failure).
3. `cargo build --release --locked --target <target> -p glyph-desktop` → `target\<target>\release\glyph.exe`.
4. Warns if `.tools\ffmpeg\bin\ffmpeg.exe` is missing (needed for video import and MP4/WebM export, and copied into the package by the next step).
5. With `-Package`, calls `scripts\package-windows.ps1 -Toolchain <target>`.

## FFmpeg for the Windows package

Place a Windows x64 static build of FFmpeg at `.tools\ffmpeg\bin\ffmpeg.exe` (for example the "essentials" release from the FFmpeg build linked on ffmpeg.org; FFmpeg's licence depends on the exact build configuration. Copy the licence/copyright files supplied with that exact build (typically named LICENSE* or COPYING*) somewhere under .tools\\ffmpeg\\; packaging refuses to bundle ffmpeg.exe if none are found and places them under ffmpeg\\licenses\\ in the release). Optionally also `.tools\ffmpeg\bin\ffprobe.exe`. The application discovers it at runtime in `ffmpeg\` next to `glyph.exe` (`glyph_media::video::ffmpeg_path`), from `GLYPH_FFMPEG`, or on `PATH`; the package step copies `ffmpeg\` beside the executable so no environment variable is needed.

## Package layout

`scripts\package-windows.ps1` (param `-Toolchain msvc|gnu`) creates:

```
dist\glyph-0.1.0-windows-x64\
  glyph.exe
  glyph.ico
  README.md
  ffmpeg\ffmpeg.exe          (when .tools\ffmpeg\bin\ffmpeg.exe exists)
  ffmpeg\ffprobe.exe         (when .tools\ffmpeg\bin\ffprobe.exe exists)
dist\glyph-0.1.0-windows-x64.zip
dist\glyph-0.1.0-windows-x64.zip.sha256
dist\glyph-0.1.0-setup.exe   (when makensis is on PATH)
dist\glyph-0.1.0-setup.exe.sha256 (with the setup exe)
```

Then verify the checksum (`Get-FileHash -Algorithm SHA256 dist\glyph-0.1.0-windows-x64.zip`) matches the `.sha256` file.

## Installer (NSIS)

With NSIS installed (`makensis.exe` on `PATH`), the package script runs:

```powershell
makensis /DVERSION=0.1.0 scripts\installer.nsi
```

`scripts\installer.nsi` installs `dist\glyph-<VERSION>-windows-x64\*` into `$PROGRAMFILES64\GLYPH`, writes the uninstaller and the `Software\Microsoft\Windows\CurrentVersion\Uninstall\GLYPH` registry entry (display name, version, publisher, icon, size estimate), adds Desktop and Start Menu shortcuts, and registers the `.glyph` file association (`glyph.exe --open "%1"`). Uninstall removes the files, shortcuts, registry key and association. It requests administrator rights (`RequestExecutionLevel admin`). The installer is unsigned: Windows SmartScreen will warn on first download.

## Verify on Windows

Run on a real Windows 10/11 x64 desktop (not Wine, not a cross-compile):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\verify-windows.ps1
```

or pass `-Exe .\dist\glyph-0.1.0-windows-x64\glyph.exe`. The script creates a test PNG with `System.Drawing`, then runs `glyph.exe` with `--data-dir` (a temp folder), `--smoke-ms`, and each of `--image ...,--export ...`, `--flow`, `--video ...` (when FFmpeg is present) and `--gpu`, checking:

- `startup`, `image_import`, `export_png`, `flow_run` and `video_import` each exit with code 0 within their timeout;
- the exported PNG exists and is larger than 1024 bytes;
- the `--gpu` run prints `GPU post: Vulkan` or `GPU post: Direct3D 12` — on a Windows 10/11 machine Direct3D 12 is expected; `CPU (no GPU adapter)` is reported as a failure in this check because the release target requires the GPU path to initialise;
- when no `ffmpeg.exe` is found in `.tools\ffmpeg\bin` or next to `glyph.exe`, `video_import` is reported FAIL.

The script prints one `[PASS]`/`[FAIL]` line per check (the detail for smoke runs is the exit code) and exits non-zero if any failed. It does not inspect the `GLYPH_SMOKE_OK` line content itself; it relies on the exit code, which the smoke mode sets to 1 on any failed action.

## Release checklist

1. Version bumped in `Cargo.toml` (`[workspace.package] version`), `Cargo.lock` refreshed (`cargo build --workspace`), `CHANGELOG.md` updated.
2. `docs/` build and link check pass (links are relative files; verify every `docs/` link resolves).
3. `cargo fmt --check`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`, `cargo test -j 2 --workspace` all green.
4. Golden images reviewed if the renderer or defaults changed.
5. `scripts\build-windows.ps1 -Package` completes on Windows.
6. `scripts\verify-windows.ps1` reports PASS on every check on Windows 10/11 x64.
7. If the installer is shipped: install, launch, open a `.glyph` file, uninstall, confirm files and registry entries are gone.
8. Attach the zip, its `.sha256` and (optionally) the setup exe.

## Quick export formats and dependencies

Still PNG/JPEG/WebP/BMP/TIFF and animated GIF work without FFmpeg. MP4, WebM, video import and audio muxing need `ffmpeg.exe`. The Export sheet disables MP4/WebM when FFmpeg is not found.
