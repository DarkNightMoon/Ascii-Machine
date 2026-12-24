# Project state

_Updated: 2026-12-24_

GLYPH is a native Windows desktop application (Rust + GPUI + wgpu) implementing the PROJECT GLYPH master specification: 91 ASCII/print/pixel render modes, 28 post effects, 100 style tiles, 171 generative presets, a node-based Flow engine, image/video media with FFmpeg, and still/GIF/video export.

## Summary

| Layer | State |
|---|---|
| Engine crates (`crates/glyph-*`, 11 crates) | Feature-complete for the specified engine scope; 63 integration tests pass, including 91 golden images and a real FFmpeg-backed media/export path. |
| Desktop app (`apps/glyph-desktop`) | Studio, Flow and Media workspaces, all overlays, 9 unit tests; builds clean; smoke runs (image → export, Flow, video, GPU probe) pass on Linux under a display. Not visually reviewed on Windows. |
| GPUI bridge (`crates/glyph-gpui-bridge`) | Document, undo/redo, shortcuts, settings, autosave/recovery, export job, GPU post toggle. |
| Windows deliverable | Build/package/installer/verify PowerShell scripts and an application icon exist; no Windows `.exe`, zip or installer has been produced in this workspace (Linux only, no MSVC/MinGW linker, PowerShell or NSIS). |
| Documentation | Complete set in `docs/` plus this file, `README.md`, `FEATURE_MATRIX.md`, `IMPLEMENTATION_LOG.md`, `BLOCKERS.md`, `CHANGELOG.md`. |
| Benchmarks | `glyph-bench` release binary, `benchmarks/results.json`, `benchmarks/RESULTS.md` (recorded on this Linux container). |

## Commands that verify the current state

```bash
cargo fmt --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 2 --workspace
cargo build -j 2 -p glyph-desktop
./target/debug/glyph --data-dir /tmp/glyph-doc-smoke --smoke-ms 600 --flow
```

The last recorded run of these commands is in `IMPLEMENTATION_LOG.md` (Milestone 2) with counts and output lines.

## Known gaps (details in `BLOCKERS.md` and `FEATURE_MATRIX.md`)

- No Windows binary, package or installer was built or run; PowerShell and NSIS scripts are unexecuted.
- No real GPU adapter in this container: WGSL post shaders are compiled by wgpu's NOOP validation backend, but pixel parity between the GPU grade and CPU grade has not been observed on hardware. Mode rendering and export stay on the CPU by design.
- The GPUI window has not been inspected visually (headless container); layout is covered only by compile-time checks and unit tests.
- Generative providers are tested at protocol level; no live ComfyUI or hosted endpoint was called.
- `shaders/` WGSL for the 91 modes (as opposed to the post passes) do not exist; modes are implemented in Rust on the CPU.
- Deep links and MCP tools from the reference web product are not implemented (see `FEATURE_MATRIX.md`).
- No `LICENSE` file despite the `Apache-2.0` declaration in `Cargo.toml`.

## Repository state

- Git history: `ed43cf6` (workspace starting point), `aee9172` (Milestone 1: crop/rotate, GPU post, golden tests, parameter audit), plus the Milestone 2 commit (benchmarks, Windows scripts, icon, documentation). Files not committed yet at the time of writing are listed by `git status`.
- No git remote is configured.
- `.tools/ffmpeg/bin/ffmpeg` is a gitignored Linux binary used by tests and local smoke runs.
