# UI architecture

The desktop layer is `apps/glyph-desktop` (binary `glyph`, built on GPUI 0.2 with `gpui_platform`). It is deliberately thin: every state change, validation, undo step, render and export goes through `glyph_gpui_bridge::App` (`crates/glyph-gpui-bridge`), which has no GPUI dependency and is unit-testable. The GPUI layer owns layout, widgets, pointer/keyboard input and an image cache; it reads the bridge and calls bridge methods.

## Module map (`apps/glyph-desktop/src/`)

| File | Responsibility |
|---|---|
| `main.rs` | Argument parsing, data directory, GPUI app/window creation, headless smoke hooks. |
| `app.rs` | `GlyphApp` (GPUI view), event handling, drag state, overlays, status bar, toasts, workspace dispatch. |
| `studio.rs` | Studio workspace: left Styles/Recipes/Generate tabs, centre preview with pan/zoom and compare view, timeline, right Style/Effects/Grade/Crop/Text tabs. |
| `flow.rs` | Flow workspace: toolbar, catalogue palette, node canvas, wires, inspector, preview pane. |
| `media.rs` | Media workspace: source sidebar, video viewer, transport, timeline with thumbnails. |
| `overlays.rs` | Modal dialogs: recovery, discard confirm, settings, export, path prompt, shortcuts, command palette. |
| `render_image.rs` | `ImageCache` turning a bridge `Bitmap` into a GPUI image (checksum-keyed, bounded). |
| `theme.rs` | `Theme` tokens (dark and light palettes, type scale, spacing). |
| `widgets.rs` | Shared controls: buttons (`BtnKind`), sliders, tabs, toggles, text fields, scroll areas. |
| `glyph_gpui_bridge::app` | `App`: document, settings, history, engine, playback, export job, toasts, dialogs. |

## Window shell

- 1440 × 900 default window, title "GLYPH", last-window-closed quit.
- Top bar: workspace switcher (Studio `Ctrl+1`, Flow `Ctrl+2`, Media `Ctrl+3`), project name and dirty marker, Quick Export, Export, theme toggle, command palette.
- Workspace area (Studio, Flow or Media), with the right panel shown or hidden per workspace.
- Status bar (`statusbar`): current mode, image size, zoom, GPU status ("CPU" or "GPU post: Vulkan|Direct3D 12"), export progress, flow status, transient messages.
- Toasts (`toasts`): success/info/error cards with a dismiss button; the latest error is also kept in `last_error` until dismissed.

## Workspaces

### Studio (`studio.rs`)

| Area | Contents |
|---|---|
| Left panel (`LeftTab`) | `Styles`: category filter (10 categories from `RenderMode::category`), search, 100 style tiles from `glyph_presets::library`; clicking applies the style seed and mode. `Recipes`: saved style recipes (apply/delete/add current). `Generate`: generative preset picker grouped by `GenGroup`, aspect/resolution/strength, direction prompt, provider status and Run button (see `docs/GENERATIVE_AI.md`). |
| Centre | Preview canvas of the rendered source with pan/zoom (`Ctrl+=`, `Ctrl+-`, `Ctrl+0`, `F` fit), split compare with the original (`C`), playback timeline with play/pause (`Space`), frame step (`Left`/`Right`) and scrubber. Crop handles are drawn when the Crop tab is active. |
| Right panel (`RightTab`) | `Style`: the selected mode's declared parameters (`glyph_core::params`) with sliders, toggles, choices, colour swatches, seed and randomize; reset per mode and reset all. `Effects`: the 28 post effects in processing order, each with enable toggle, parameter controls and a Pro badge. `Grade`: levels (in/out black/white, gamma), curve, saturation, hue, greyscale, overlay colour and opacity. `Crop`: X/Y/W/H numeric fields, aspect lock, rotate 90° left/right, flip horizontal/vertical, reset. `Text`: text layers (content, font, size, colour, position, alignment, outline/background). |

Panels can be toggled with `Ctrl+B` (left) and `Ctrl+Alt+B` (right); `F11` hides both for a full-screen preview (`hide_panels`).

### Flow (`flow.rs`)

- Left: node catalogue grouped by the 7 categories in `docs/FLOW_ENGINE.md`; click or drag to add at the view centre.
- Centre: node graph canvas with pan (drag empty space), zoom (wheel), node cards showing sockets and titles, bezier wires, selection, drag-to-connect (click an output, click an input; invalid targets show the validation error as a toast). Bypassed nodes are dimmed.
- Right: inspector for the selected node with typed controls from the node spec, bypass toggle, delete/duplicate buttons. A preview toggle runs `run_flow` and shows the output image.
- Toolbar: add node menu, organise (`Shift+O`), fit view, zoom controls, run, preview toggle.

### Media (`media.rs`)

- Sidebar: current source summary (name, dimensions, format, size), video info (codec, fps, duration, frames, pixel format, audio), import buttons.
- Centre: image or decoded video frame at the current playback time.
- Transport: play/pause, step back/forward, speed selector (0.25×–4×), time readout.
- Timeline: scrubber and `thumbnails(n)` strip from `glyph_media::VideoSource`; seeking decodes the frame at the new time.

## Overlays (`overlays.rs`, `Overlay` enum)

| Overlay | Opened by | Behaviour |
|---|---|---|
| `Settings` | Settings button | Theme, panel defaults, workspace, Pro styles/effects toggle (`allow_pro`), zoom, compare split, autosave interval (clamped to 1 s–3600 s on load), default export format/fps/scale/destination, shortcut editor (rebind, reset one, reset all). Saved to `settings.json` in the data directory. |
| `Export` (`ExportDraft`) | Export button / `Ctrl+E` | Format, destination path, scale, fps, duration, quality, audio; format buttons for MP4/WebM are disabled without FFmpeg; shows progress, cancel, done/failed state. `Ctrl+Shift+E` Quick Export reuses the settings defaults and opens the path prompt. |
| `Path(PathKind)` | Open, Save As, Import Image/Video, Export destination | Text entry for a file or directory; validates existence and extension through the bridge; used for headless-less automation and keyboard-driven flows. |
| `Shortcuts` | `F1` or Help button | Read-only list of all 34 commands and their current bindings. |
| `Palette` | `Ctrl+K` | Fuzzy search over the 34 commands with their shortcut strings; Enter runs the highlighted command. |

Recovery and unsaved-changes prompts are dialog state in the bridge (`glyph_gpui_bridge::app::Dialog`: `ConfirmDiscard`, `ExportSheet`, `Shortcuts`, `Recover { name, path }`), rendered by `render_recovery` and `render_confirm_discard` in `overlays.rs`.

## Keyboard shortcuts (`crates/glyph-gpui-bridge/src/shortcuts.rs`)

Bindings are strings parsed into `Shortcut { ctrl, shift, alt, key }` (lowercase tokens, `Mod` aliases to Ctrl on Windows/Linux). `Command::ALL` has 34 entries. Defaults:

| Command | Keys | Command | Keys |
|---|---|---|---|
| New project | Ctrl+N | Studio workspace | Ctrl+1 |
| Open project | Ctrl+O | Flow workspace | Ctrl+2 |
| Save | Ctrl+S | Media workspace | Ctrl+3 |
| Save as | Ctrl+Shift+S | Generative panel | Ctrl+G |
| Import image | Ctrl+I | Toggle left panel | Ctrl+B |
| Import video | (unbound) | Toggle right panel | Ctrl+Alt+B |
| Export | Ctrl+E | Fit view | F |
| Quick export | Ctrl+Shift+E | Zoom in / out / 100% | Ctrl+= / Ctrl+- / Ctrl+0 |
| Undo / Redo | Ctrl+Z / Ctrl+Shift+Z | Compare original | C |
| Play / pause | Space | Prev / next frame | Left / Right |
| Fullscreen | F11 | Command palette | Ctrl+K |
| Toggle light / dark | Ctrl+Shift+L | Reset parameters | (unbound) |
| Randomize seed | R | Duplicate node | Ctrl+D |
| Delete selection | Delete | Organise graph | Shift+O |
| Cancel job | (unbound, Esc in dialogs) | Keyboard shortcuts | F1 |

(Commands listed with "(unbound by default)" have a `Command` entry and appear in the palette/settings but the default map returns `None`; bind them in Settings → Shortcuts.) User overrides are stored in `Settings.shortcut_overrides` keyed by command id (`project.save`, `view.fit`, …) and only differences from defaults are persisted.

## Theme (`theme.rs`)

`Theme` carries surface, panel, border, text, muted, accent and danger colours plus radii and font sizes; dark and light variants are selected by `theme_dark`. All colours are plain `Rgba`/`gpui::hsla` values, no images. Widgets take `&Theme` and never hard-code colours.

## Headless smoke mode

`glyph` accepts `--data-dir <dir>`, `--open <file>`, `--smoke-ms <n>` and the action flags `--image <png>`, `--video <file>`, `--flow`, `--gpu`, `--export <file>`. With `--smoke-ms` the app runs the requested actions, prints one `GLYPH_SMOKE_OK` (or `GLYPH_SMOKE_FAIL`) line to stdout, and exits; without a display it fails at window creation, so it is meant for Windows desktop/CI or X11/Wayland sessions. See `docs/TESTING.md`.

## GPUI usage notes

- Keep bridge calls out of `render`; `render` reads cached images and spawns work on `cx.spawn`.
- Image conversion is cached by bitmap checksum in `ImageCache` (`render_image.rs`); do not decode on every frame.
- Slider drags update the document with `*_live` bridge methods and push one undo step on mouse-up.
- Text input shares a single `input_buf` routed by `InputTarget`, so only one field is focused at a time.

## Tests

Nine `#[test]` unit tests live in `apps/glyph-desktop/src/`: `app.rs` (export path keeps directory and swaps extension; retarget is idempotent; destination extension selects format), `media.rs` (`fit_dims` keeps aspect and handles degenerate input; timecode formatting), `overlays.rs` (every path kind has a title and hint; format labels and groups cover all formats), `render_image.rs` (RGBA→BGRA conversion and cache by pointer). The bridge has `tests/suite/tests/bridge.rs` (8 tests) covering projects, recipes, undo/redo, shortcuts, settings, export state and startup recovery.
