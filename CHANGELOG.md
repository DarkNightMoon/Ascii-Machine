# Changelog

All notable changes to GLYPH. Format follows Keep a Changelog; versions follow the workspace version in `Cargo.toml`.

## [Unreleased] — Milestone 2

### Added

- GPU post processing (wgpu, Vulkan/Direct3D 12): colour grade runs as a fullscreen WGSL pass when an adapter exists, with automatic CPU fallback; `--gpu` flag, `GLYPH_GPU=1` and status-bar backend label.
- `glyph-bench` benchmark binary and recorded results (`benchmarks/RESULTS.md`, `benchmarks/results.json`).
- Windows release tooling: `scripts/build-windows.ps1`, `scripts/package-windows.ps1`, `scripts/installer.nsi`, `scripts/verify-windows.ps1`.
- Application icon (`assets/icons/glyph.ico`, `assets/icons/glyph-256.png`).
- Documentation: `README.md`, `FEATURE_MATRIX.md`, `PROJECT_STATE.md`, `IMPLEMENTATION_LOG.md`, `BLOCKERS.md`, `CHANGELOG.md`, and `docs/` pages for architecture, rendering engine, effect catalogue, GPU interop, Flow engine, media engine, export system, project format, UI architecture, generative AI, limits and errors, testing, building, release, performance and troubleshooting.

### Fixed

- Renderers read undeclared parameter keys (oil paint, watercolour, chrome, thin film, marble, molten, crystallise, emboss, pixel sort, zigzag/saw, light wind) so several parameters had no effect; they now use the declared keys and respect their ranges.
- `pixelsort` and `thin film` rendered identical images; both now differ.
- `shaders/post/glitch.wgsl` used the reserved WGSL keyword `active`; renamed to `on`.
- The wgpu NOOP validation backend was never enabled, so WGSL shaders were not compiled during tests; they are now validated in CI-capable environments without a GPU.

## [0.1.0] — Milestone 1 (`aee9172`)

### Added

- Crop/rotate/flip for preview, Flow, export and the Studio Crop tab.
- Golden-image test suite with 91 reference PNGs (`tests/golden/`, `GLYPH_UPDATE_GOLDEN=1` to regenerate).
- GPU post shader set (`shaders/post/*.wgsl`) and `GpuPostProcessor`.

### Changed

- Studio deferred actions are queued instead of dropped during renders.
