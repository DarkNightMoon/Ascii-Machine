# Performance

GLYPH renders every one of its 91 modes on the CPU. GPU post passes (wgpu) handle the colour grade when an adapter is available; effects, mode rendering and character/text rasterisation stay on the CPU. This is deliberate: it keeps output identical across machines and means a missing GPU driver or Vulkan/Direct3D 12 feature degrades to `CPU (no GPU adapter)` instead of failing.

## Running the benchmark

```bash
PATH="$PWD/.tools/ffmpeg/bin:$PATH" cargo run --release -p glyph-bench -- --out benchmarks/results.json --update-readme
```

`glyph-bench` (`benchmarks/bench/src/main.rs`) measures with `std::time::Instant`, reports median and p95 in milliseconds, writes `benchmarks/results.json` and regenerates `benchmarks/RESULTS.md`. `--update-readme` rewrites only the table between the markers in `RESULTS.md`. FFmpeg must be on `PATH` for the GIF/MP4 rows.

## What is measured

| Row | Workload |
|---|---|
| `render.all_91_modes` | Total time to render all 91 modes once at 320×240 with default parameters |
| `render.per_mode_median` | Median of the per-mode times; the five slowest modes are listed individually |
| `pipeline.<mode>` | Full `pipeline::render` (mode + post chain + grade) at 1280×720, 3 runs, for `characters`, `block-chars`, `halftone`, `pixelsort`, `shatter` |
| `pipeline.16_post_fx` | 640×360 with all 16 free post effects enabled, 3 runs |
| `export.still.*` | PNG, JPEG, WebP encode of a 1920×1080 still, 2 runs each |
| `export.gif` | 480×360, 1 s at 12 fps |
| `export.mp4` | 640×360, 1 s at 24 fps through FFmpeg |

The synthetic source is a 4-channel gradient with pseudo-random speckle so effects have real detail to work on; default mode parameters are used.

## Recorded results (this workspace)

Measured in the cloud container (4 vCPU, 12 GB RAM, no GPU; unoptimised VM, Linux x86-64) with `--release`:

| Benchmark | Detail | Runs | Median (ms) | p95 (ms) |
|---|---|---:|---:|---:|
| render.all_91_modes | 320x240, default params | 1 | 636.24 | 20.06 |
| render.per_mode_median | 320x240, default params | 1 | 4.44 | 20.06 |
| render.slowest.radialblur | 320x240, default params | 1 | 46.93 | 46.93 |
| render.slowest.characters | 320x240, default params | 1 | 43.82 | 43.82 |
| render.slowest.edgeglow | 320x240, default params | 1 | 27.83 | 27.83 |
| render.slowest.flowfield | 320x240, default params | 1 | 25.85 | 25.85 |
| render.slowest.asciiStudio | 320x240, default params | 1 | 20.06 | 20.06 |
| pipeline.characters | 1280x720, empty post fx | 3 | 98.92 | 143.92 |
| pipeline.block-chars | 1280x720, empty post fx | 3 | 98.48 | 98.91 |
| pipeline.halftone | 1280x720, empty post fx | 3 | 23.22 | 23.37 |
| pipeline.pixelsort | 1280x720, empty post fx | 3 | 15.22 | 15.32 |
| pipeline.shatter | 1280x720, empty post fx | 3 | 61.46 | 61.75 |
| export.still.png | 1920x1080, 1x | 2 | 724.92 | 752.08 |
| export.still.jpeg | 1920x1080, 1x | 2 | 435.03 | 439.02 |
| export.still.webp | 1920x1080, 1x | 2 | 382.00 | 384.79 |
| export.gif | 480x360, 1s @12fps | 1 | 449.27 | 449.27 |
| export.mp4 | 640x360, 1s @24fps | 1 | 563.10 | 563.10 |
| pipeline.16_post_fx | 640x360, all free effects | 3 | 125.29 | 125.54 |

Notes on reading these numbers:

- These are from a shared cloud container with an unknown virtualised CPU, not from a reference Windows desktop. Use them for relative comparisons on the same machine; expect different absolute values on real hardware. Re-run the benchmark on the target Windows machine before quoting figures there.
- Rows with `Runs = 1` report the single measurement in both the median and p95 column (for `all_91_modes`, p95 is the slowest single mode, not the total).
- Character-based modes (`characters`, `block-chars`) and radial blur are the slowest at 320×240; `pixelsort` and `halftone` are the fastest at 720p.
- PNG export at 1080p is dominated by deflate compression; JPEG and WebP encode faster.

## Design choices that affect speed

- **Per-pixel parallelism**: render loops are written so the compiler auto-vectorises over contiguous rows; there are no locks inside a frame, and scratch buffers are allocated per call rather than shared.
- **Character rendering**: glyph atlases are rasterised once per (font, size, charset) from the embedded DejaVu fonts (`crates/glyph-core/src/font.rs`, `crates/glyph-render/src/glyphs.rs`), then blitted; modes with thousands of characters reuse the atlas.
- **Pipeline caching**: mode output is rendered once per preview update; post effects run as sequential separable passes in the fixed order defined in `crates/glyph-effects/src/passes.rs`. GPU grade uploads the frame once and runs one fullscreen draw.
- **Flow**: the engine caches node outputs by a hash of kind, params, bypass and upstream keys, so changing one parameter re-runs only that node and its descendants.
- **Preview**: the Studio preview renders at the canvas size; export re-renders at the export scale. Neither path upscales an already-rendered bitmap.
- **Video**: frames are decoded on demand through FFmpeg (`decode_frame`) and an LRU frame cache (256 MiB default); the timeline uses evenly spaced thumbnails instead of decoding the whole clip.

## Profiling tips

- `perf record` on Linux or the Visual Studio profiler on Windows, built with `--release` and `debug = true` in the profile if symbols are wanted.
- To isolate the effect chain, compare `pipeline.<mode>` (post chain empty) with the same workload inside Studio with effects enabled; `benchmarks/bench` already includes `pipeline.16_post_fx` for the all-free-effects case.
- The GPU post path only does grade; if `--gpu` reports `CPU (no GPU adapter)`, grade runs on the CPU and will show a small difference in `pipeline.*` timings (the benchmark always uses the CPU grade).
