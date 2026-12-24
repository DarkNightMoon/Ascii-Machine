# Testing

All tests are standard Cargo tests. The workspace has 12 crates, a test crate (`tests/suite`) and a benchmark binary (`benchmarks/bench`). FFmpeg-backed tests use the Linux binary at `.tools/ffmpeg/bin/ffmpeg` (`.tools/` is ignored by git); set `GLYPH_FFMPEG` to point at any other FFmpeg.

## Commands

```bash
cargo fmt --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 2 --workspace
```

Use `-j 2` on small machines: the wgpu/GPUI dependency tree is large and linking several test binaries at once can exhaust memory.

Optional environment for the golden tests and the GPU test:

```bash
# Rewrite tests/golden/<mode>.png from the current renderer (review the diff!)
GLYPH_UPDATE_GOLDEN=1 cargo test -j 2 -p glyph-tests --test golden
```

`GLYPH_UPDATE_GOLDEN` is read at test time; committing regenerated goldens is a deliberate change (a renderer or parameter change), not a test fix.

## Test layout

| File | Tests | Covers |
|---|---:|---|
| `tests/suite/tests/render.rs` | 4 | Every one of the 91 modes renders an image of the expected size; Pro tier gate and free fallback; animation frames differ over time; GPU post pipeline validation and grade parity (skips pixel comparison when the wgpu backend is validation-only). |
| `tests/suite/tests/golden.rs` | 3 | Every golden PNG matches a fresh render (mean abs diff ≤ 1.5, max channel diff ≤ 24); `tests/golden/` lists exactly the 91 catalogue ids; goldens are distinct (≤ 2 duplicate groups) and not flat. |
| `tests/suite/tests/flow.rs` | 9 | Catalogue covers all categories; connect type check, cycle and single-input rules; cycle detection; missing required input; run/cache/invalidate; transforms and composite; blend, mask, grade, bypass; generative node callback; serialise, duplicate, remove, layout. |
| `tests/suite/tests/media.rs` | 8 | PNG round trip and recipe chunk; still encoders; rejects unsupported/oversized images; still dimension ceiling; bundled FFmpeg present; parse FFmpeg output; video probe, frame decode and playback on a generated clip; frame cache LRU. |
| `tests/suite/tests/export.rs` | 6 | Option validation; dimensions and scaled render; still exports for every still format; cancel token stops export; GIF export and limits; MP4 with audio mux, probed with FFmpeg. |
| `tests/suite/tests/project.rs` | 7 | Document round trip with embedded asset; damaged/truncated files rejected; save/open/recents/`.bak` recovery; autosave recovery and crash flag; migration from v0; crop validation; crop region, rotation and flip maths. |
| `tests/suite/tests/presets.rs` | 9 | 171 presets in 10 groups; published names present; per-preset validation and prompt; strength bands; search and groups; recipes match mode ids; recipe reset and layer; recipe encode/decode errors; recipe file and library. |
| `tests/suite/tests/ai_assets_bridge.rs` | 6 | Ledger debit/refund/rollover/rate limit; preflight checks; failure refunds and records history; success debits and dimensions; ComfyUI workflow shape; source JPEG bounded. |
| `tests/suite/tests/assets.rs` | 3 | Import, dedupe, metadata, remove; favourites, recents, collections, tags, search; thumbnails, stats, backup and prune (SQLite in a temp dir). |
| `tests/suite/tests/bridge.rs` | 8 | Import/mode/param/undo/redo; save/open round trip and recents; autosave tick and recovery; shortcut resolve/rebind/conflicts/palette; dispatch and shortcut handling; quick export job; crop/rotate/flip reach preview and export; Flow workspace run and crop. |
| `apps/glyph-desktop/src/*.rs` | 9 | Export path helpers, `fit_dims`/timecode, overlay labels for every path kind and format, image cache conversion. |

Total: 63 integration tests plus 9 desktop unit tests = 72.

The `#[test]` functions under `tests/suite/tests` link all bridge crates; the first run compiles the workspace. Tests that need FFmpeg skip with a clear message only if neither `.tools/ffmpeg/bin/ffmpeg` nor `GLYPH_FFMPEG` is present — in this workspace the bundled binary is present, so they run.

## Golden images

`tests/golden/` holds one 64×48 PNG per render mode (`<mode.id()>.png`), rendered from `test_card()` in `tests/suite/tests/golden.rs` — a gradient with a checker band, a bright speckle band and a diagonal region designed so each mode's structure is exercised. After the render, `encode_png(bitmap, Some("golden:<id>"))` stores the mode id in the recipe chunk.

Adding a mode: add the variant and id, run `GLYPH_UPDATE_GOLDEN=1 cargo test -p glyph-tests --test golden`, inspect the new PNG, commit it with the code.

## GPU post test

`gpu_post_shaders_validate_and_grade_pass_runs` creates `GpuPostProcessor::new()`. On a real Vulkan/Direct3D 12 adapter it asserts that `apply_grade` (saturation 150, hue +20°) differs from the CPU grade by at most 3 per channel, and that a curve grade returns `Err` (forces CPU fallback). On machines without an adapter (including this Linux container, which has no Vulkan driver) wgpu's NOOP validation backend compiles all WGSL pipelines and the test checks the 8 pipeline names and the curve refusal, then returns early.

## Headless smoke checks

The `glyph` binary has a scripted mode that opens the real window, runs the requested actions inside the window task, prints one summary line and exits after `--smoke-ms <n>`. It therefore needs a display server (on Windows it runs directly; on headless Linux use Xvfb or a Wayland/X11 session). It is not a separate headless code path: it exercises `GlyphApp::new` and the bridge controller.

```bash
# 1) create a test card and a 1-second clip (Linux FFmpeg here; on Windows use ffmpeg.exe)
.tools/ffmpeg/bin/ffmpeg -y -f lavfi -i testsrc=size=320x240:rate=10 -frames:v 1 /tmp/glyph-docs/card.png
.tools/ffmpeg/bin/ffmpeg -y -f lavfi -i testsrc=size=320x240:rate=12:duration=1 /tmp/glyph-docs/clip.mp4

# 2) image -> preview -> PNG export
./target/debug/glyph --data-dir /tmp/glyph-doc-smoke --smoke-ms 600 --image /tmp/glyph-docs/card.png --export /tmp/glyph-docs/out.png

# 3) video import and playback tick
./target/debug/glyph --data-dir /tmp/glyph-doc-smoke --smoke-ms 600 --video /tmp/glyph-docs/clip.mp4

# 4) Flow graph (4 nodes, evaluated)
./target/debug/glyph --data-dir /tmp/glyph-doc-smoke --smoke-ms 600 --flow

# 5) request GPU post (falls back to CPU when no adapter)
./target/debug/glyph --data-dir /tmp/glyph-doc-smoke --smoke-ms 600 --gpu
```

Expected stdout: one `GLYPH_SMOKE_OK workspace=... preview=... media=... flow_nodes=... flow_eval=...` line (with the matching flags `true`), plus `GLYPH_SMOKE_EXPORT_OK path=... bytes=...` when `--export` is given, and `[glyph] GPU post: <backend>` or `[glyph] CPU (no GPU adapter)` / `[glyph] CPU (<error>)` on stderr with `--gpu`. Exit code is 0 on success and 1 after `GLYPH_SMOKE_FAIL <message>`.

Other flags: `--data-dir <dir>` overrides the data directory, `--open <file.glyphproj>` opens a project after startup, and `GLYPH_GPU=1` requests GPU post without `--gpu`.

`scripts/verify-windows.ps1` runs the same five checks against `glyph.exe` on Windows and asserts on the output.

## Benchmarks

```bash
PATH="$PWD/.tools/ffmpeg/bin:$PATH" cargo run --release -p glyph-bench -- --out benchmarks/results.json --update-readme
```

See `docs/PERFORMANCE.md` and `benchmarks/RESULTS.md`.
