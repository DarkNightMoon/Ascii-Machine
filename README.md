# GLYPH

GLYPH is a native Windows 10/11 desktop application for turning photos, video frames and AI-generated images into ASCII, print, pixel, glitch, glass and geometric art. It is written in Rust on GPUI (UI) and wgpu (GPU post passes) and works fully offline: no account, no telemetry, and local rendering for all 91 styles.

It is for designers, zine makers and creative coders who want a fast, reproducible styling tool with a visual node graph (Flow), video frame capture, style recipes, and export to PNG/JPEG/WebP/GIF/MP4/WebM.

## What is in the box

- **91 render modes** across 10 categories (ASCII & text, pixel & blocks, print & paper, geometric, distort, light, glass, material, glitch, procedural), with **100 style tiles** as curated starting points.
- **28 post effects** in a fixed order (16 free, 12 Pro) plus colour grade (levels, curve, saturation, hue, greyscale, overlay).
- **Crop, rotate and flip** applied in preview, Flow and export, editable in the Studio Crop tab.
- **Flow**: a node graph with 27 node kinds (inputs, transforms, styles, effects, compositing, generative, outputs), typed sockets, cycle checks and result caching.
- **Media**: image import with size limits, FFmpeg-backed video import, frame decoding, playback, stepping and speed control.
- **Export**: still PNG/JPEG/WebP/BMP/TIFF, animated GIF, MP4 (H.264) and WebM (VP9) with optional audio, scale 1–4× re-render, progress and cancel.
- **Projects**: `.glyphproj` files with embedded assets and checksum, autosave every 30 s, crash recovery, recent list, `.bak` fallback.
- **Generative presets**: 171 prompts in 10 groups; local ComfyUI or an OpenAI-compatible endpoint, credits, rate limit and history.
- **Interface**: Studio, Flow and Media workspaces, command palette, 34 rebindable shortcuts, light/dark themes, settings saved as JSON.

## Install and build

Requirements: Rust stable 1.85+ with `rustup`. On Windows, also the Visual Studio "Desktop development with C++" workload (MSVC linker and Windows SDK). FFmpeg is optional at build time and required at runtime for video and MP4/WebM; a packaged Windows build bundles `ffmpeg.exe`.

```bash
git clone <repository> glyph && cd glyph        # or open your checkout
cargo build -j 2 -p glyph-desktop                # debug app -> target/debug/glyph(.exe)
cargo build -j 2 --release -p glyph-desktop      # release app
```

On Windows, the release build and packaging script runs format check, clippy, tests, the build and the zip/installer in one go:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Package
```

Full build notes (crates, toolchains, platform packages, disk use) are in `docs/BUILDING.md`.

## First success in five minutes

1. Build the desktop app (`cargo build -j 2 -p glyph-desktop`).
2. Check FFmpeg (needed only for video and MP4/WebM). In this repository a Linux binary is bundled under `.tools/ffmpeg/bin/ffmpeg`; on Windows put `ffmpeg.exe` there or set `GLYPH_FFMPEG`.

   ```bash
   .tools/ffmpeg/bin/ffmpeg -version | head -1
   ```

3. Run the test suite (all 72 tests, including 91 golden images and FFmpeg export tests):

   ```bash
   cargo test -j 2 --workspace
   ```

   The last run here reported: `9 passed` for the desktop unit tests, then `6, 3, 8, 6, 9, 3, 8, 9, 7, 4 passed` across the ten integration test files — 72 passed, 0 failed.

4. Try the app without touching a project. On a desktop session (Windows, or Linux with X11/Wayland) run `glyph.exe`. For a scripted check, make a test image and export it:

   ```bash
   .tools/ffmpeg/bin/ffmpeg -y -f lavfi -i testsrc=size=320x240:rate=10 -frames:v 1 /tmp/card.png
   ./target/debug/glyph --data-dir /tmp/glyph-smoke --smoke-ms 600 --image /tmp/card.png --export /tmp/out.png
   ```

   Real output from this workspace:

   ```text
   GLYPH_SMOKE_EXPORT_OK path=/tmp/glyph-docs/out2.png bytes=6075
   ```

5. In the app itself: click **Import image**, pick a photo, choose a tile in the left **Styles** panel, adjust parameters on the right **Style** tab, then **Export** (`Ctrl+E`). To try video frame capture, switch to **Media** (`Ctrl+3`) and import a clip.

The remaining smoke checks (Flow graph, video import, GPU probe) are described in `docs/TESTING.md`.

## Configuration

| What | How |
|---|---|
| Data directory | `--data-dir <dir>`, else `GLYPH_DATA_DIR`, else `%APPDATA%\Glyph` on Windows or `$XDG_DATA_HOME/Glyph` / `~/.local/share/Glyph` on Linux. Holds `settings.json`, `recent.json`, `autosave/`, `session.lock` and the asset library database. |
| Open a project at startup | `glyph --open <file.glyphproj>` |
| FFmpeg location | `GLYPH_FFMPEG=<path to ffmpeg(.exe)>`, else `.tools/ffmpeg/bin/`, `ffmpeg/` beside the executable, or `PATH`. |
| GPU post | `--gpu` or `GLYPH_GPU=1`; the status bar shows `GPU post: Vulkan` / `GPU post: Direct3D 12` or `CPU`. Without an adapter GLYPH renders on the CPU. |
| Settings | Saved in `<data-dir>/settings.json` from Settings: theme, panel visibility, Pro styles/effects toggle (`allow_pro`, on by default), zoom, autosave interval, default export options, shortcut overrides. |
| Local ComfyUI | `GLYPH_COMFYUI_URL` (default `http://127.0.0.1:8188`) and `GLYPH_COMFYUI_CHECKPOINT`. |
| OpenAI-compatible images | `GLYPH_AI_BASE_URL`, `GLYPH_AI_KEY_ENV` (name of the env var holding the key, default `GLYPH_AI_API_KEY`), `GLYPH_AI_MODEL` (default `gpt-image-1`); hosted providers also require the generator's sign-in flag, which this build leaves off. |
| Smoke mode | `--smoke-ms <n>` with optional `--image`, `--video`, `--flow`, `--gpu`, `--export <file>`; prints `GLYPH_SMOKE_OK` / `GLYPH_SMOKE_EXPORT_OK` and exits. |

The full error-code and limit tables are in `docs/LIMITS_AND_ERRORS.md`.

## Project layout

```
Cargo.toml               workspace manifest (version 0.1.0, Rust 1.85, Apache-2.0)
crates/glyph-core        modes (91), params, palettes, ramps, dither (15+15), bitmap, fonts, errors
crates/glyph-effects     28 post effects, blurs, warps, colour grade, character effects
crates/glyph-render      CPU renderers, pipeline, crop/rotate, wgpu post processor
crates/glyph-media       image I/O, FFmpeg video, playback clock/cache, limits
crates/glyph-export      still, GIF, MP4/WebM export
crates/glyph-flow        node graph, 27-kind catalogue, engine and cache
crates/glyph-project     document model, .glyphproj codec, store/autosave/recovery
crates/glyph-presets     100 style tiles, recipes, 171 generative presets
crates/glyph-ai          ComfyUI and OpenAI-compatible providers, credits ledger
crates/glyph-assets      SQLite asset library
crates/glyph-gpui-bridge UI-independent controller (document, undo, shortcuts, settings, export job, GPU toggle)
apps/glyph-desktop       GPUI application (Studio, Flow, Media), binary `glyph`
tests/suite              integration tests (63) + tests/golden (91 reference PNGs)
benchmarks/bench         `glyph-bench` and recorded results (RESULTS.md, results.json)
shaders/post             8 WGSL post pipelines + shared helpers
assets/                  fonts, application icon, sample media
presets/                 example recipe/style/generative JSON files
scripts/                 Windows build, package, NSIS installer, verification
docs/                    reference and guides (see below)
```

## Documentation

| Page | Contents |
|---|---|
| `docs/ARCHITECTURE.md` | Crates, data flow, threading, persistence |
| `docs/RENDERING_ENGINE.md` | Mode catalogue, pipeline stages, crop/rotate, character rendering |
| `docs/EFFECT_CATALOG.md` | All 28 effects, parameters, free/Pro split, order |
| `docs/GPU_INTEROP.md` | wgpu setup, backends, shared shader code, fallback rules |
| `docs/FLOW_ENGINE.md` | Graph model, node kinds, validation, execution and cache |
| `docs/MEDIA_ENGINE.md` | Image I/O, FFmpeg usage, playback, limits |
| `docs/EXPORT_SYSTEM.md` | Formats, options, encoding, progress and cancel, app integration |
| `docs/PROJECT_FORMAT.md` | `.glyphproj` binary layout, document fields, store/recovery |
| `docs/UI_ARCHITECTURE.md` | Workspaces, overlays, shortcuts, theme, smoke mode |
| `docs/GENERATIVE_AI.md` | Presets, providers, credits, history, error codes |
| `docs/LIMITS_AND_ERRORS.md` | Limits table and every error code |
| `docs/TESTING.md` | Test layout, golden updates, smoke commands, GPU test |
| `docs/BUILDING.md` | Requirements, commands, features, platform notes |
| `docs/RELEASE.md` | Windows build, package, installer, verification, checklist |
| `docs/PERFORMANCE.md` | Benchmark method, recorded numbers, design choices |
| `docs/TROUBLESHOOTING.md` | FFmpeg, GPU fallback, Pro lock, export errors, recovery, data dir |
| `docs/REFERENCE_AUDIT.md` | Feature parity notes against the reference product |
| `FEATURE_MATRIX.md` | Status of every specified feature |
| `PROJECT_STATE.md`, `IMPLEMENTATION_LOG.md`, `BLOCKERS.md`, `CHANGELOG.md` | Current state, history, open items, user-facing changes |

## Troubleshooting (short version)

- **FFmpeg not found / MP4 and WebM disabled**: set `GLYPH_FFMPEG` to `ffmpeg.exe`, or place it at `.tools\ffmpeg\bin\ffmpeg.exe` (development) or `ffmpeg\ffmpeg.exe` next to `glyph.exe` (package).
- **`--gpu` prints `CPU (no GPU adapter)`**: no Vulkan/Direct3D 12 device available; rendering and export still work on the CPU. Update the graphics driver on Windows.
- **"Recover unsaved project?"**: GLYPH found an autosave from a crashed session or a damaged project file; choose Recover or Discard.
- **"This style is Pro" / `style_needs_pro`**: turn on "Pro effects" in Settings → Effects (on by default).
- **Import or export refuses with a limit error**: see `docs/LIMITS_AND_ERRORS.md` (200 MiB file ceiling, 25 MP images, 9,000 video frames, 2,048 px / 4 MP GIF).
- **`--smoke-ms` hangs or fails**: it needs a desktop session (Xvfb on headless Linux).

More in `docs/TROUBLESHOOTING.md`.

## Status and licence

This workspace is at the end of Milestone 2 (see `IMPLEMENTATION_LOG.md`). The Windows executable, zip, installer and their verification script have not been run on Windows yet; `BLOCKERS.md` lists what remains. The package metadata declares Apache-2.0 (`Cargo.toml`); the DejaVu fonts bundled in `assets/fonts/` are under their own licence (`assets/fonts/DejaVu-LICENSE.txt`). A top-level `LICENSE` file has not been added yet.
