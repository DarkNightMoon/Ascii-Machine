# Feature matrix

Status of every feature area against the GLYPH master specification. Legend: **Done** = implemented and covered by a test or verified command in this workspace; **Partial** = implemented with a named gap; **Not started** = absent from the codebase.

| Area | Spec item | Status | Evidence / gap |
|---|---|---|---|
| Core | 91 render modes in 10 categories, stable ids | Done | `crates/glyph-core/src/mode.rs`; `tests/suite/tests/render.rs::every_render_mode_produces_an_image`; `tests/golden/` has 91 PNGs |
| Core | 100 style tiles over the 91 modes | Done | `crates/glyph-core/src/tiles.rs` (`TILES`); 6+6+15+15+8+4+10+11+16+9 = 100 |
| Core | Shared parameter algebra, ranges, defaults, clamping | Done | `crates/glyph-core/src/params.rs`, `specs.rs`; parameter-key audit in Milestone 1 (`aee9172`) |
| Core | 15 dither algorithms and 15 dither palettes | Done | `crates/glyph-core/src/dither.rs` (`DitherAlgo::ALL`, `DitherPalette::ALL`) |
| Core | Free vs Pro tier gate (15 free modes, 76 Pro modes; 16 free effects, 12 Pro) | Done | `Tier` in `crates/glyph-core/src/mode.rs`, `EffectSpec::pro`; `style_needs_pro` / `effect_needs_pro`; `allow_pro` setting |
| Core | Embedded DejaVu fonts | Done | `crates/glyph-core/src/font.rs`, `assets/fonts/` |
| Effects | 28 post effects in fixed order (16 free, 12 Pro) | Done | `crates/glyph-effects/src/lib.rs` `PIPELINE_ORDER`, `effect_specs()`; `docs/EFFECT_CATALOG.md` |
| Effects | Levels/curves, saturation, hue, greyscale, colour overlay | Done | `crates/glyph-effects/src/grade.rs`; `shaders/post/grade.wgsl` mirrors it |
| Rendering | CPU rendering for all modes | Done | `crates/glyph-render/src/*.rs`; 91 golden images |
| Rendering | Crop, rotate 90°/arbitrary, flip H/V in preview, Flow, export and Studio Crop tab | Done | `glyph_core::Crop`, `pipeline::render` with crop; `App::set_crop`; `tests/suite/tests/bridge.rs`; Milestone 1 |
| Rendering | GPU post passes (wgpu): colour grade on GPU, CPU fallback | Done (post only) | `crates/glyph-render/src/gpu.rs`, 8 pipelines; `--gpu` / `GLYPH_GPU=1`; `tests/suite/tests/render.rs::gpu_post_shaders_validate_and_grade_pass_runs`. Modes still render on CPU; GPU export not wired |
| Rendering | GPU WGSL shaders for all modes | Not started | `shaders/post/` has 9 WGSL files; other `shaders/*` dirs are empty. The spec's mode shaders are replaced by the CPU renderer |
| Media | PNG/JPEG/WebP/GIF/BMP/TIFF decode, size/pixel limits | Done | `crates/glyph-media/src/image_io.rs`, `limits.rs`; `tests/suite/tests/media.rs` |
| Media | FFmpeg video probe, frame decode, playback, speed, seek, timeline | Done | `crates/glyph-media/src/video.rs`, `player.rs`; `tests/suite/tests/media.rs`; Media workspace |
| Media | Bundled Linux FFmpeg for tests | Done | `.tools/ffmpeg/bin/ffmpeg` (gitignored, Linux ELF) |
| Media | Bundled Windows `ffmpeg.exe` | Not started | Windows binary cannot be obtained in this Linux workspace; `docs/RELEASE.md` explains where to place it |
| Export | Still PNG/JPEG/WebP/BMP/TIFF | Done | `crates/glyph-export/src/lib.rs`; `tests/suite/tests/export.rs` |
| Export | Animated GIF with limits | Done | `export_gif`; `tests/suite/tests/export.rs::gif_export_and_limits` |
| Export | MP4 (H.264) and WebM (VP9) via FFmpeg, audio mux | Done | `export_video`; `mp4_export_and_audio_mux` |
| Export | Cancel, progress, scale 1–4× re-render, transparent PNG | Done | `CancelToken`, `Progress`, `ExportState`; `cancel_token_stops_export` |
| Flow | Typed node graph, 27 node kinds, validation, cycle detection, cache | Done | `crates/glyph-flow`; `tests/suite/tests/flow.rs` (9 tests) |
| Flow | Flow workspace UI, inspector, preview | Done | `apps/glyph-desktop/src/flow.rs`; `--flow` smoke |
| Presets | 100 style tiles with shared parameters and recipe ids | Done | `crates/glyph-presets/src/library.rs`, `recipe.rs`; `tests/suite/tests/presets.rs` |
| Presets | Recipe string (`recipe:v1:`), PNG `glyph-recipe` chunk, reset-then-layer | Done | `crates/glyph-presets/src/recipe.rs`, `image_io.rs`; `recipe_encode_decode_roundtrip_and_errors` |
| Presets | 171 generative presets in 10 groups | Done | `crates/glyph-presets/src/generative.rs`; `catalogue_has_171_presets_in_10_groups` |
| AI | ComfyUI local provider | Done (protocol-level) | `crates/glyph-ai/src/comfyui.rs`; workflow shape test; no live ComfyUI server in this workspace, so end-to-end generation against a server is not verified |
| AI | OpenAI-compatible HTTP provider | Done (protocol-level) | `crates/glyph-ai/src/http.rs`; requires `GLYPH_AI_BASE_URL`, key via env var, and `signed_in` (no sign-in flow in this build) |
| AI | Credits, rate limit, history, refund on failure | Done | `crates/glyph-ai/src/ledger.rs`, `engine.rs`; `tests/suite/tests/ai_assets_bridge.rs` |
| Project | `.glyphproj` container with assets and CRC32 | Done | `crates/glyph-project/src/codec.rs`; `tests/suite/tests/project.rs`; `docs/PROJECT_FORMAT.md` |
| Project | Atomic save, `.bak`, autosave, crash recovery, recent list | Done | `crates/glyph-project/src/store.rs`, bridge `startup_recovery` |
| Project | Plain JSON documents and v0 migration | Done | `store::migrate`; `migration_from_v0` |
| Assets | SQLite asset library: import, dedupe, search, tags, collections, thumbnails, backup | Done | `crates/glyph-assets`; `tests/suite/tests/assets.rs` (3 tests) |
| UI | GPUI desktop app: Studio, Flow, Media workspaces; panels; overlays; command palette | Done (source) | `apps/glyph-desktop/src/`; unit tests; smoke runs under a display. Visual review of the running window was not possible in this headless container |
| UI | 34 commands, rebindable shortcuts | Done | `crates/glyph-gpui-bridge/src/shortcuts.rs`; `tests/suite/tests/bridge.rs` |
| UI | Settings persistence (`settings.json`) | Done | `crates/glyph-gpui-bridge/src/settings.rs` |
| Docs | README, ARCHITECTURE, FEATURE_MATRIX, PROJECT_STATE, IMPLEMENTATION_LOG, BLOCKERS, CHANGELOG | Done | Repository root |
| Docs | Engine and reference docs (`docs/`) | Done | `ARCHITECTURE`, `RENDERING_ENGINE`, `EFFECT_CATALOG`, `GPU_INTEROP`, `FLOW_ENGINE`, `MEDIA_ENGINE`, `EXPORT_SYSTEM`, `PROJECT_FORMAT`, `UI_ARCHITECTURE`, `GENERATIVE_AI`, `LIMITS_AND_ERRORS`, `TESTING`, `BUILDING`, `RELEASE`, `PERFORMANCE`, `TROUBLESHOOTING`, `REFERENCE_AUDIT` |
| Tests | Unit/integration suite | Done | 72 tests (63 integration + 9 desktop unit), including 3 golden tests; `docs/TESTING.md` |
| Tests | Windows verification script | Done (script), not executed | `scripts/verify-windows.ps1`; needs Windows 10/11 |
| Benchmarks | Reproducible benchmark binary and recorded results | Done | `benchmarks/bench`, `benchmarks/RESULTS.md`, `benchmarks/results.json` |
| Build | Windows build, package zip, NSIS installer, icon | Done (scripts/icon), not executed | `scripts/build-windows.ps1`, `package-windows.ps1`, `installer.nsi`, `assets/icons/glyph.ico`; no PowerShell/NSIS/linker here |
| Build | Non-Windows native APIs | Not applicable | GLYPH uses GPUI + wgpu which target Windows; no platform-specific code besides paths |
| Spec extras | Deep links (`?r=`, `?recipe=`, `?project=`, `?demo=`) | Not started | These are URL parameters of the reference web product; a native desktop app has no URL router. Listed in `docs/REFERENCE_AUDIT.md` as web-only |
| Spec extras | MCP tools (`stylize_image`, `decode_recipe`, `encode_recipe`) | Not started | MCP server was not requested by this project's desktop scope; the same operations exist as library functions (`glyph_render::pipeline::render`, `glyph_presets::recipe::{encode, decode}`) |
| Spec extras | Use honouring of `LICENSE` file | Partial | `Cargo.toml` declares `license = "Apache-2.0"`; no `LICENSE` file is present in the repository yet |
