# Implementation log

Chronological record of the work built in this workspace. Only commands run in the session are recorded, with their real outcomes.

## Milestone 1 — commit `aee9172`

_"Milestone 1: crop/rotate in preview+export+Studio, GPU post passes, golden tests, parameter key audit"_

- **Crop/rotate/flip** (`crates/glyph-render/src/pipeline.rs`, `crates/glyph-gpui-bridge/src/app.rs`, `apps/glyph-desktop/src/{studio,app}.rs`): `Crop` carries rectangle, rotation and flip; `pipeline::render` applies it before mode rendering; preview, Flow and export all pass it; Studio gets a Crop tab and on-canvas handles; bridge `set_crop` records undo.
- **GPU post** (`crates/glyph-render/src/gpu.rs`, `shaders/post/grade.wgsl`): `GpuPostProcessor` with wgpu (Vulkan, Direct3D 12, NOOP validation), fullscreen-triangle render pass, `apply_grade`; pipeline falls back to CPU grade when no adapter or when the grade has a curve. `--gpu` / `GLYPH_GPU=1` / status bar report the active backend.
- **Golden tests** (`tests/suite/tests/golden.rs`, `tests/golden/*.png`): 91 reference PNGs (64×48 test card), thresholds mean ≤ 1.5 / max ≤ 24, `GLYPH_UPDATE_GOLDEN=1` regenerates.
- **Benchmarks** (`benchmarks/bench`): 91-mode sweep, per-mode median, five slowest, 720p pipeline for 5 modes, 16 post effects, still/GIF/MP4 export; results written to `benchmarks/results.json` and `benchmarks/RESULTS.md`.
- **Parameter-key audit**: renderers in `material.rs`, `glitch.rs`, `distort.rs`, `light.rs` were reading undeclared parameter keys (silently zero); rewritten to declared keys. `pixel_sort` and `thin_film` no longer produce identical images (90 unique hashes of 91 before the Milestone 2 additions).
- **UI pending-action fix**: Studio's deferred actions (buttons pressed during render) now apply through a single `StudioAction` queue rather than being dropped.

Verification at the time: `cargo fmt --check`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`, `cargo test -j 2 --workspace` (72 tests including golden), `cargo build -j 2 --workspace`, and smoke runs for Flow, image export and video — all exit 0.

## Milestone 2 — this commit

_"Milestone 2: benchmarks, Windows build/package/verify scripts, icon, documentation"_

Code fixes found while finishing Milestone 1:

- `crates/glyph-render/src/gpu.rs`: the NOOP backend now enables `backend_options.noop.enable = true` in `try_backends`; without it the validation backend returned no adapter, so the WGSL shaders were never actually compiled in this container. With it, the GPU post test compiles all 8 pipelines.
- `shaders/post/glitch.wgsl`: renamed identifier `active` to `on` (reserved WGSL keyword; the shader had never been validated before the NOOP change).
- `Cargo.toml`: wgpu features `["wgsl", "vulkan", "dx12", "noop"]`.
- `crates/glyph-gpui-bridge/src/app.rs`: `enable_gpu_post()` and `gpu_status`; preview builds pass `.with_gpu(gpu)`.
- `apps/glyph-desktop/src/{main,app}.rs`: `--gpu` flag and `GLYPH_GPU=1`; `SmokeOptions.gpu_post`.

Deliverables:

- `benchmarks/` — `glyph-bench` source, `results.json`, `RESULTS.md` (regenerated after the parameter audit; 18 rows).
- `scripts/build-windows.ps1`, `scripts/package-windows.ps1`, `scripts/installer.nsi`, `scripts/verify-windows.ps1`.
- `assets/icons/glyph.ico` (16–256 px) and `assets/icons/glyph-256.png`.
- Documentation: `README.md`, `FEATURE_MATRIX.md`, `PROJECT_STATE.md`, `IMPLEMENTATION_LOG.md`, `BLOCKERS.md`, `CHANGELOG.md`, and in `docs/`: `ARCHITECTURE.md`, `RENDERING_ENGINE.md`, `EFFECT_CATALOG.md`, `GPU_INTEROP.md`, `FLOW_ENGINE.md`, `MEDIA_ENGINE.md`, `EXPORT_SYSTEM.md`, `PROJECT_FORMAT.md`, `UI_ARCHITECTURE.md`, `GENERATIVE_AI.md`, `LIMITS_AND_ERRORS.md`, `TESTING.md`, `BUILDING.md`, `RELEASE.md`, `PERFORMANCE.md`, `TROUBLESHOOTING.md` (alongside the existing `REFERENCE_AUDIT.md`).

Verification of the final code (Linux x86-64 container, 4 vCPU, no GPU; `RUSTUP_HOME=/tmp/rustuphome`):

- `cargo fmt --check` — exit 0.
- `cargo clippy -j 2 --workspace --all-targets -- -D warnings` — exit 0 (after removing five redundant `.into()` calls in `benchmarks/bench/src/main.rs` that clippy flagged).
- `cargo test -j 2 --workspace` — exit 0, 72 passed, 0 failed: desktop unit 9; `ai_assets_bridge` 6, `assets` 3, `bridge` 8, `export` 6, `flow` 9, `golden` 3, `media` 8, `presets` 9, `project` 7, `render` 4.
- `cargo build -j 2 -p glyph-desktop` — exit 0; `cargo check --locked --workspace` — exit 0; `cargo build -j 2 --release --locked -p glyph-bench` — exit 0.
- Smoke (`target/debug/glyph` rebuilt after the last code change):
  - `--image /tmp/glyph-docs/card.png --export /tmp/glyph-docs/out2.png` → `GLYPH_SMOKE_EXPORT_OK path=/tmp/glyph-docs/out2.png bytes=6075`, exit 0;
  - `--flow` → `GLYPH_SMOKE_OK workspace=Flow preview=false media=false flow_nodes=4 flow_eval=0 flow_preview=false`, exit 0;
  - `--video /tmp/glyph-docs/clip.mp4 --gpu` → stderr `[glyph] CPU (no GPU adapter)`, stdout `GLYPH_SMOKE_OK workspace=Media preview=false media=true flow_nodes=0 flow_eval=0 flow_preview=false`, exit 0.

Not verified in this environment: any Windows build/package/installer/verify-script run, real-GPU pixel parity, visual inspection of the GPUI window, live generative-provider calls (see `BLOCKERS.md`).
