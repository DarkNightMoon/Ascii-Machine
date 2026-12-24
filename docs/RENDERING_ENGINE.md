# Rendering engine

`crates/glyph-render` implements the 91 render modes, each a pure function `fn(&Bitmap, &State, &RCtx) -> Bitmap`. The entry point for callers is `glyph_render::pipeline::render` (covered in `docs/ARCHITECTURE.md`).

## Catalogue

| Thing | Count | Source of truth |
|---|---:|---|
| Render modes | 91 | `crates/glyph-core/src/mode.rs` (`RenderMode::ALL`) |
| Mode categories | 10 | `Category` enum in `mode.rs` |
| Style tiles | 100 | `crates/glyph-core/src/tiles.rs` |
| Tone ramps | 17 in groups | `crates/glyph-core/src/ramps.rs` |
| Dither algorithms/palettes | 15 | `crates/glyph-core/src/dither.rs` |
| Named palettes | catalogue | `crates/glyph-core/src/palettes.rs` |
| Post effects | 28 (16 free, 12 Pro) | `crates/glyph-effects/src/lib.rs` |

Each mode declares: a stable id (`RenderMode::id()`, used in projects, presets and golden files), a display name, a category, a tier (Free/Pro), a grid kind (char grid vs gridless), and its parameter list with ranges and defaults (`mode.rs`, `specs.rs`).

## Mode families

Dispatch is in `crates/glyph-render/src/lib.rs` (`render_style`). Modes are grouped by implementation module:

| Module | Examples of mode families | Technique |
|---|---|---|
| `glyphs.rs` | Characters, ASCII Studio, typed text, stacked characters | Luminance mapped to characters from the chosen charset/ramp, drawn with embedded DejaVu fonts or bitmap glyphs into a character grid. |
| `pixel.rs` | Pixelate, mosaic, blocks, dither/mosaic mixes | Grid cell colour sampling, optional dithering through the 15 dither tables. |
| `print.rs` | Halftone, CMYK screen, relief/print variants | Dot/line screens, ink coverage from luma, indexed palettes. |
| `distort.rs` | Zigzag (`ripple`), Ripple (`zigzag`), wave, swirl | Coordinate warps sampled bilinearly; see the naming note below. |
| `geometric.rs` | Tiles, circles, lines, diagonal, specimen | Repeated geometry per cell with colour ramps from the source. |
| `glass.rs` | Shatter, crushed glass, frosted, refraction | Voronoi/facet refraction and specular highlights. |
| `light.rs` | Neon, glow, light rays, light wind, bloom-like | Additive light accumulation from bright source edges. |
| `material.rs` | Oil paint, watercolour, chrome, thin film, marble, molten, crystallise, emboss, Kuwahara | Filter and shading models over the source (fbm noise, gradients, normal maps). |
| `glitch.rs` | Datamosh, RGB split, slice shift, pixel sort, scan tear | Row/block displacement, channel offsets, run sorting. |
| `helpers.rs` | shared sampling, blur, palette mapping, `paint_color`, dither | Utilities used by the families. |

Parameter names: every parameter a renderer reads must exist in that mode's declared parameter list in `crates/glyph-core/src/specs.rs` (the audit in Milestone 1 removed every renderer read of an undeclared key, so sliders now affect the mode).

Naming quirk kept from the reference product: effect id `ripple` is labelled **ZigZag** and effect id `zigzag` is labelled **Ripple** (see `crates/glyph-effects/src/passes.rs`, `"ripple" => // Labelled ZigZag`). Docs and UI use the labels; project files and code use the ids.

## Inputs

`State { mode, params }` plus `RenderOptions { frame, time, animate, allow_pro }`. Parameter defaults come from `specs.rs`; missing params in a loaded project fall back to defaults. `allow_pro` gates the 12 Pro modes and Pro effects (`style_needs_pro` error otherwise).

## Determinism

Renderers are deterministic functions of (source pixels, mode, params, frame/time). Any animation uses `time`, never wall-clock time. This is what makes golden images (`tests/golden/`) stable, and what the Flow cache keys on.

## Quality checks

- `tests/suite/tests/render.rs`: every one of the 91 modes renders a non-empty image of the expected size; animation frames differ; Pro gating; GPU shader compile/run.
- `tests/suite/tests/golden.rs`: every mode is rendered over a fixed 64×48 test card (gradient, checker band, bright speckle band, diagonal) and compared with a checked-in PNG in `tests/golden/<id>.png` (mean channel diff ≤ 1.5, max ≤ 24 per 8-bit channel). A second test asserts the golden directory has exactly one PNG per mode; a third asserts renders are distinct (at most two duplicate groups and two flat images) so a broken mode cannot hide behind a matching golden.
