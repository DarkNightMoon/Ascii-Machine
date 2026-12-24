# Troubleshooting

## FFmpeg is not found

Symptom: video import fails with `media_ffmpeg_missing` ("FFmpeg was not found; set GLYPH_FFMPEG or place it in .tools/ffmpeg/bin"), or MP4/WebM are disabled in the Export sheet.

Checks, in the order `ffmpeg_path()` searches (`crates/glyph-media/src/video.rs`):

1. `GLYPH_FFMPEG` environment variable points at the FFmpeg executable itself (not its folder).
2. `.tools/ffmpeg/bin/ffmpeg` (or `ffmpeg.exe` on Windows) relative to the current directory or its parent.
3. `.tools/ffmpeg/bin/ffmpeg(.exe)` or `ffmpeg/ffmpeg(.exe)` next to `glyph.exe` or in up to 12 parent directories of the executable — this is how the packaged Windows build finds its bundled copy.
4. `ffmpeg` on `PATH`.

On Windows, the packaged zip puts `ffmpeg.exe` at `ffmpeg\ffmpeg.exe` next to `glyph.exe`. For a development checkout, place it at `.tools\ffmpeg\bin\ffmpeg.exe` or set the variable:

```powershell
$env:GLYPH_FFMPEG = 'C:\tools\ffmpeg\bin\ffmpeg.exe'
glyph.exe
```

In this Linux workspace `.tools/ffmpeg/bin/ffmpeg` is a Linux binary; it cannot be copied into a Windows package.

## GPU post says "CPU (no GPU adapter)"

Symptom: `glyph --gpu` prints `[glyph] CPU (no GPU adapter)` or `[glyph] CPU (<error>)`, and rendering still works.

Meaning: wgpu could not create a Vulkan or Direct3D 12 device; the app fell back to the CPU grade. This is expected on machines without a GPU driver (and in this Linux container, which has no Vulkan driver). On Windows 10/11, update the graphics driver; Direct3D 12 is available through WARP even without a discrete GPU in most setups, so a persistent failure usually means a driver or remote-session issue. `[glyph] GPU post: Vulkan` or `GPU post: Direct3D 12` in the status bar confirms the GPU path is active. `GLYPH_GPU=1` requests the same path as `--gpu` at startup.

## A style or effect is locked

Symptom: applying a Pro style shows `style_needs_pro` or enabling a Pro effect shows `effect_needs_pro`.

Settings → EFFECTS → "Pro effects" ("Allow Pro-only post effects and styles", `allow_pro`) is on by default. If it was turned off, Pro tiles show a badge and refuse to apply, falling back to a free style. Turn the setting back on; the choice is saved in `settings.json`.

## Export fails with a limit error

| Message code | Cause | Fix |
|---|---|---|
| `export_frame_limit` | duration × fps > 9,000 frames | shorten the duration or lower fps |
| `export_gif_limit` | GIF larger than 2,048 px or 4 MP | lower scale |
| `export_source_too_large` | still long edge > 16,384 px, or export with no source imported | lower scale; import an image first |
| `export_format_unavailable` | format not valid for this encoder | choose another format |
| `export_encode_failed` with "export cancelled" | you pressed Cancel | re-run |
| `media_ffmpeg_missing` / `media_ffmpeg_failed` | MP4/WebM without FFmpeg or FFmpeg error | see above |

The full table is in `docs/LIMITS_AND_ERRORS.md`.

## An image or video is rejected on import

- `media_hard_ceiling`: file over 200 MiB.
- `media_image_too_large`: over 40 MiB decoded or over 25 megapixels. Downscale the file outside GLYPH first.
- `media_video_too_large`: video over 150 MiB.
- `media_unsupported_format`: extension not in the supported list (`png jpg jpeg webp gif bmp tif tiff` for images; `mp4 mov webm mkv avi m4v mpg mpeg ogv` for video), or the file's signature does not match, or the video has no video stream.
- `media_codec_unsupported`: FFmpeg reported a codec GLYPH does not list; re-encode to H.264 MP4.

## "Recover unsaved project?" at startup or when opening a project

GLYPH writes an autosave every 30 seconds (configurable 1–3600 s in Settings) to `<data-dir>/autosave/` and keeps a session lock file. If the previous session did not close cleanly, or a project file is damaged, the app offers recovery. Choosing Recover loads the newest of: the autosave, then `<name>.glyphproj.bak`. Choosing Discard removes the autosave. The message tells you which source was used ("main project file is damaged …; recovered from autosave|backup").

If a project fails to open completely, every attempt's cause is listed in the `recipe_malformed` message. A file saved by a newer format version says "project was saved by a newer GLYPH version (format N)" — open it with that newer build. There is no migration path backwards: v0 bare-JSON documents are migrated on load via `glyph_project::store::migrate`, v1 containers are read directly.

## Settings or a project file is corrupt

- `settings.json` (in the data directory) that fails to parse is reset to defaults at startup with the message "settings were reset: <error>"; out-of-range values are clamped. Delete it to reset shortcuts, theme and panel layout.
- `Cargo.lock` is committed; if `cargo build --locked` complains, you changed a manifest — run `cargo build --workspace` without `--locked` to refresh it and commit the lockfile.

## Where is my data?

The data directory is chosen as: `--data-dir <dir>` argument, else `GLYPH_DATA_DIR`, else `%APPDATA%\Glyph` on Windows (or `$XDG_DATA_HOME/Glyph`, `~/.local/share/Glyph` on Linux). It holds `settings.json`, `recent.json`, `autosave/`, `session.lock` and the asset library database. Deleting it resets all preferences and the library; it does not touch project files.

## Smoke mode fails or hangs

- `--smoke-ms` requires a desktop session; without one the window cannot open. On a headless Linux machine run under Xvfb/Wayland, or run the tests instead (`cargo test`).
- Smoke exits 1 and prints `GLYPH_SMOKE_FAIL <message>` when an action fails (missing `--image` file, export error, Flow error). `GLYPH_SMOKE_EXPORT_FAILED` means the export job finished with `ExportState::Failed`; its message follows on the same line.
- A video smoke with `--video` needs FFmpeg.

## Golden tests fail after a renderer change

Only regenerate when the change is intended and reviewed:

```bash
GLYPH_UPDATE_GOLDEN=1 cargo test -j 2 -p glyph-tests --test golden
git diff --stat tests/golden
```

If only a few images changed, inspect them (`git diff --no-index` or open the PNGs) before committing. Do not regenerate to hide an unexplained failure.

## GPUI window or build problems on Linux

GLYPH needs X11 or Wayland libraries to open its window (the `x11`/`wayland` features of GPUI). CI/containers without a display can still run `cargo test` and the library crates. The wgpu test falls back to the NOOP validation backend when no Vulkan loader is installed.
