# GLYPH architecture

GLYPH is a native Windows creative workstation (Rust 2021, edition 2021, MSRV 1.85) for turning images and video into stylised ASCII, pixel, glitch, halftone, glass and material renders, composing effects in a node Flow, generating images with providers, and exporting stills, GIF and MP4.

The code is a Cargo workspace. The engine crates are UI-agnostic; the desktop binary and the headless bridge are thin layers on top.

```mermaid
flowchart TB
    subgraph Desktop["apps/glyph-desktop (GPUI views)"]
        D[studio.rs / flow.rs / media.rs / overlays.rs]
    end
    subgraph Bridge["crates/glyph-gpui-bridge"]
        A[App controller: doc, state, history, autosave, export job]
    end
    subgraph Engine
        C[glyph-core: modes, tiles, ramps, dither, params, state, errors, Crop, fonts]
        E[glyph-effects: 28 post effects, grade, passes]
        R[glyph-render: 91 modes, pipeline, GPU post]
        F[glyph-flow: graph, catalog (27 nodes), execution, cache]
        M[glyph-media: image I/O, FFmpeg video, proxy, limits]
        X[glyph-export: PNG/JPEG/WebP/BMP/TIFF, GIF, MP4/WebM]
        P[glyph-project: document model, codec, migration, JSON validation]
        PS[glyph-presets: 171 generative presets, recipes, style library]
        AI[glyph-ai: providers, HTTP, ComfyUI, credits ledger]
        AS[glyph-assets: SQLite asset index, thumbnails, tags, collections]
    end
    D --> A
    A --> R
    A --> F
    A --> X
    A --> M
    A --> P
    A --> PS
    A --> AI
    A --> AS
    R --> C
    R --> E
    X --> R
    X --> M
    F --> R
    P --> C
    AI --> AS
```

## Crates

| Crate | Lines (src) | Responsibility |
|---|---:|---|
| `crates/glyph-core` | ~4200 | Catalogue types: 91 `RenderMode` variants in 10 categories, 100 style tiles, 17 tone ramps, 15 dither tables, parameter specs, `State` (mode + params), structured `GlyphError` with stable codes, `Bitmap`/`Rgba`, colour helpers (sRGB/HSL/luma), `Crop` (rect + rotation + flip), embedded DejaVu fonts and bitmap font rasterisation. No I/O. |
| `crates/glyph-effects` | ~2700 | 28 post-processing effects (16 free, 12 Pro) plus levels, curves, saturation/hue, colour overlay/greyscale, and the text layer. CPU reference implementation and the effect spec table. |
| `crates/glyph-render` | ~5300 | One function per render family and `pipeline::render`, the single end-to-end pipeline used by preview and export: crop → overlay/pre-grade → style render → post effects → grade → text. `gpu.rs` holds the wgpu post processor (8 WGSL shaders). |
| `crates/glyph-flow` | ~1950 | Flow graph model (`Graph`, `Node`, `Edge`), node catalogue (27 kinds), validation (types, required sockets, cycle detection), execution with a content-addressed cache, per-node previews. |
| `crates/glyph-media` | ~850 | Image decode/encode (PNG, JPEG, WebP, BMP, TIFF), documented limits, FFmpeg discovery and probing, video decode/encode, frame proxy for scrubbing, playback clock. |
| `crates/glyph-export` | ~640 | Still export (5 formats), animated GIF, MP4/WebM through FFmpeg; 1–4× scale, progress callbacks, cancellation, option validation. |
| `crates/glyph-project` | ~900 | Versioned project document (`format: glyph-project`, version 1), JSON validation with unknown-field rejection, version migration, embedded/external source refs. |
| `crates/glyph-presets` | ~1100 | 171 generative presets in 10 groups, effect/style recipes, user style library. |
| `crates/glyph-ai` | ~1000 | Provider abstraction (HTTP providers and local ComfyUI), generation jobs, credit ledger with refunds, error mapping. No secrets are stored in the document. |
| `crates/glyph-assets` | ~610 | SQLite asset library: imported images, videos, generated images, exports; favourites, recents, collections, tags, thumbnails. |
| `crates/glyph-gpui-bridge` | ~2400 | Headless application controller (`App`) shared by the UI and the integration tests: document state, undo/redo history, autosave + crash recovery, settings, shortcuts, export job, Flow run, media import, project save/open. |
| `apps/glyph-desktop` | ~6100 | GPUI desktop application: window shell, Studio/Flow/Media workspaces, overlays/modals, theme, widgets, keyboard routing, headless smoke modes. |

## Render pipeline

`glyph_render::pipeline::render` is the only render path (preview, still export, GIF and video frames all call it).

1. Pro-tier check (`check_tier`): a Pro mode/effect without `allow_pro` fails with `style_needs_pro`.
2. Crop/rotation/flip (`Crop::apply`): fractions of the source, clockwise rotation in 90° steps, optional horizontal/vertical flip.
3. Source pre-grade: colour overlay, brightness/contrast, etc. from `State`.
4. Style render: dispatch on `RenderMode` into a family module (`glyphs`, `pixel`, `print`, `distort`, `geometric`, `glass`, `light`, `material`, `glitch`, `helpers`).
5. Post effects in fixed order (`glyph_effects::apply_post_fx`).
6. Grade: levels, curves, saturation/hue, greyscale (`glyph_effects::grade`). When a GPU post processor is attached and the grade has no curve, this step runs in `grade.wgsl` instead; otherwise the CPU path is used.
7. Text layer, if set.

`RenderOptions { frame, time, animate, allow_pro }` controls animation: still preview/export uses frame 0 and time 0; animated modes evaluate at `time`.

## Data flow in the desktop app

- The GPUI view (`apps/glyph-desktop`) owns only presentation state (tabs, overlays, drag state, image cache). Everything persistent lives in `glyph_gpui_bridge::App` (`ctl` in the views).
- Each user action calls a controller method (`set_crop`, `apply_grade_field`, `set_mode`, `run_flow`, `start_export`, ...), which pushes an undo checkpoint, mutates the document/state and re-renders the preview.
- Previews render from a proxy bitmap; exports re-render from the full-resolution source at the requested scale.
- Rendering is CPU-first and synchronous in the controller; exports run on a worker thread and are polled with `poll_export()`.

## Persistence

| What | Where | Format |
|---|---|---|
| Project document | user-chosen path (`.glyphproj`: magic + version + JSON header + asset table + CRC32, see `docs/PROJECT_FORMAT.md`) | `glyph-project` v1 |
| Autosave + crash recovery | `<data-dir>/autosave/` | same document + recovery metadata |
| Preferences (theme, panels, workspace, pro toggle, shortcuts) | `<data-dir>/settings.json` | JSON |
| Asset library | `<data-dir>/library.sqlite` | SQLite |
| Generative credit ledger | `<data-dir>/` ledger file managed by `glyph-ai` | JSON |

`<data-dir>` defaults to `%APPDATA%\GLYPH` on Windows and can be overridden with `--data-dir <path>` (used by tests and smoke runs).

## Errors

Every fallible engine call returns `GlyphResult<T> = Result<T, GlyphError>`, where `GlyphError { code, message }` carries a stable snake_case code from `glyph_core::error::codes` and a user-presentable message. The controller stores the last error in `render_error`, `flow_error` or the export job state and shows it in the status bar/dialog without panicking.

## Threading and state

- `App` is single-threaded; the GPUI event loop drives it.
- Export is the only long-running worker: `start_export` spawns a thread, reports progress through shared state, honours `CancelToken`, and the UI polls `poll_export()`.
- Flow execution evaluates nodes in topological order, caches node outputs by content hash within a run, and invalidates on any input/parameter change.
- No global mutable state: catalogues are immutable statics, fonts are embedded via `include_bytes!`/`include_str!`.

## Embedded assets

Shaders (`shaders/post/*.wgsl`) and fonts (`assets/fonts/DejaVuSansMono.ttf`, `DejaVuSans-Bold.ttf`) are compiled into the binary, so the packaged app ships as `glyph.exe` plus `ffmpeg.exe` for video.
