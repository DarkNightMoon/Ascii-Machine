# Building GLYPH

GLYPH targets **Windows 10/11 x64**; it also builds and runs its full test suite on Linux (used for development and CI here). The workspace is pinned to Rust stable with `rust-version = "1.85"` (`Cargo.toml`).

## Requirements

| Need | Notes |
|---|---|
| Rust toolchain | Stable 1.85 or newer (`rustup` recommended). `rust-toolchain.toml` selects `stable`. |
| Windows target | `rustup target add x86_64-pc-windows-msvc` (default on Windows with Visual Studio Build Tools) or `x86_64-pc-windows-gnu` (needs MinGW-w64). |
| MSVC build tools (Windows, msvc target) | "Desktop development with C++" workload, including the Windows 10/11 SDK. GPUI links DirectX/DirectComposition and `dbghelp`; no extra SDK download is needed beyond the standard Windows SDK. |
| C compiler | MSVC on Windows. On Linux the default GNU toolchain (`gcc`/`ld`) builds the tests. |
| FFmpeg | Not built by Cargo. Linux test/smoke runs use `.tools/ffmpeg/bin/ffmpeg`; Windows releases ship `ffmpeg.exe` beside `glyph.exe` in an `ffmpeg\` folder (see `docs/RELEASE.md`). Optional for building — only video import, video/GIF-with-FFmpeg paths need it at runtime. |
| Disk and memory | The dependency tree (GPUI, wgpu, image, rusqlite bundled SQLite) is large; first build takes several minutes and linking peaks at roughly 4–6 GB RAM. Use `-j 2` on 8 GB machines. |

## Workspace layout

| Path | Crate / role |
|---|---|
| `crates/glyph-core` | Modes (91), parameters, palettes, ramps, dither tables, bitmap, colour, state, fonts, errors |
| `crates/glyph-effects` | Post-effect chain (28 effects), blurs, warps, grade, character effects |
| `crates/glyph-render` | CPU renderers for all modes, pipeline, GPU post passes (`gpu.rs`) |
| `crates/glyph-media` | Image I/O, FFmpeg video, playback, limits |
| `crates/glyph-export` | Still, GIF, MP4/WebM export |
| `crates/glyph-flow` | Node graph, catalogue (27 kinds), execution engine |
| `crates/glyph-project` | Document model, `.glyphproj` container, store/autosave/recovery |
| `crates/glyph-presets` | 100 style tiles, recipes, 171 generative presets |
| `crates/glyph-ai` | Providers (ComfyUI, OpenAI-compatible HTTP), credits, history |
| `crates/glyph-assets` | SQLite asset library |
| `crates/glyph-gpui-bridge` | UI-independent controller (`App`): document, undo, shortcuts, settings, export job |
| `apps/glyph-desktop` | GPUI application, binary `glyph` |
| `tests/suite` | Integration tests (`glyph-tests`) |
| `benchmarks/bench` | Benchmark binary `glyph-bench` |
| `shaders/` | WGSL sources, embedded with `include_str!` |
| `assets/` | Fonts (DejaVu, embedded), icons, sample media, thumbnails |
| `presets/` | JSON preset files for recipes/styles/generative (sample/reference) |
| `scripts/` | Windows build, package, installer and verification scripts |

`Cargo.toml` lists the 11 library crates and `apps/glyph-desktop` in `default-members`, so `cargo build` in the root builds the libraries and the `glyph` binary (`cargo build --bin glyph` also works). The integration test crate and the benchmark are not default members; run them with `-p glyph-tests`/`-p glyph-bench` or `--workspace`.

## Build commands

```bash
# library crates
cargo build -j 2

# desktop application (debug)
cargo build -j 2 -p glyph-desktop
# -> target/debug/glyph (glyph.exe on Windows)

# release, all workspace members (what the Windows script runs for the app)
cargo build -j 2 --release --locked --workspace

# cross-compile the desktop app for Windows from Linux (msvc target needs no linker until link time;
# the gnu target needs x86_64-w64-mingw32-gcc)
cargo build -j 2 --release --target x86_64-pc-windows-gnu -p glyph-desktop
```

`--locked` uses the committed `Cargo.lock`; run without it only when intentionally changing dependencies.

The dev profile uses `opt-level = 1` for workspace crates and `opt-level = 2` for dependencies, so debug builds are fast enough to run previews. Release uses `opt-level = 3`, thin LTO, one codegen unit and symbol stripping.

## Features and platform notes

- **wgpu** is built with `wgsl`, `vulkan`, `dx12` and `noop`. Windows uses Direct3D 12; Linux uses Vulkan when a driver is present and otherwise the NOOP validation backend (`--gpu` reports `CPU (no GPU adapter)`). There is no OpenGL backend.
- **GPUI 0.2** renders through DirectX on Windows and X11/Wayland on Linux. A display server is needed to open the window (including for the smoke flags in `docs/TESTING.md`).
- **rusqlite** uses the `bundled` feature, so no system SQLite is required.
- **ureq** uses rustls; no OpenSSL is needed.
- Fonts (DejaVu Sans, DejaVu Sans Mono) are embedded in `glyph-core`; `assets/fonts/` holds the source TTFs and licence notice.

## Platform package tools

On Windows with MSVC tools no extra packages are required for `cargo build`. For the optional installer, install [NSIS](https://nsis.sourceforge.io/) so `makensis.exe` is on `PATH`. PowerShell 5.1 (built into Windows 10/11) runs the scripts in `scripts/`.

## Checks after building

```bash
cargo fmt --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 2 --workspace
```

See `docs/TESTING.md` for what each suite covers and for the headless smoke flags, and `docs/RELEASE.md` for producing the Windows zip and installer.
