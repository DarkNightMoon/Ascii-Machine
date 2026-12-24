# Effect catalogue

The post-effect engine (`crates/glyph-effects`) defines 28 effects and runs them in a fixed pipeline order (`PIPELINE_ORDER` in `crates/glyph-effects/src/lib.rs`) after the style render, then the grade and the text layer. `apply_post_fx` skips `charBloom` and `charChroma` because the renderer applies those two per glyph (`crates/glyph-render/src/lib.rs` reads them from the same `PostFx`). The source of truth is `effect_specs()` in `crates/glyph-effects/src/lib.rs` (key, label, tier, parameters with ranges/defaults).

> Naming quirk kept from the reference product: effect id `ripple` is labelled **ZigZag** and `zigzag` is labelled **Ripple**. The table uses ids.

## Free effects (16)

| Id | Label | Parameters (defaults in `lib.rs`) |
|---|---|---|
| `advBlur` | Blur | directional/advanced blur |
| `vignette` | Vignette | `intensity`, `softness` |
| `scanLines` | Scan Lines | `density`, `intensity` |
| `bloom` | Bloom | `threshold`, `intensity` |
| `charBloom` | Character Bloom | character-grid glow |
| `charChroma` | Character Chroma | per-character RGB offset |
| `chromatic` | Chromatic Aberration | radial channel offset |
| `rgbSplit` | RGB Split | channel offset + angle |
| `crtCurve` | CRT Curve | barrel distortion + edge falloff |
| `filmGrain` | Film Grain | animated luminance noise |
| `pixelate` | Pixelate | block size |
| `halftone` | Halftone | dot screen |
| `filmDust` | Film Dust | speckles/scratches |
| `noise` | Noise | fine noise |
| `sharpen` | Sharpen | unsharp mask |
| `threshold` | Threshold | luma cutoff + softness |

## Pro effects (12)

These require `RenderOptions::allow_pro` (the user's Pro toggle); otherwise they return `style_needs_pro`.

| Id | Label | Parameters |
|---|---|---|
| `glitch` | Glitch | block/row displacement, RGB split |
| `ascii` | ASCII overlay | character overlay blend |
| `reduceNoise` | Reduce Noise | denoise strength |
| `diffuse` | Diffuse | frost/diffusion |
| `fragment` | Fragment | block displacement |
| `pinch` | Pinch | centre/amount |
| `spherize` | Spherize | sphere radius/amount |
| `twirl` | Twirl | twist centre/angle |
| `ripple` | **ZigZag** | `amount`, `wavelength` |
| `zigzag` | **Ripple** | `amount`, `ridges`, `radius`, `wave` |
| `polar` | Polar | rectangular ↔ polar mapping |
| `shear` | Shear | horizontal shear |

## Pipeline order and state

- Effects are applied by `glyph_effects::apply_post_fx(&mut Bitmap, &PostFx, &FxCtx, allow_pro)` in the index order of `EFFECT_SPECS`; enabling/disabling or changing parameters never reorders them.
- `PostFx` serialises each effect's enabled flag and parameters. Unknown keys are rejected during load (`unknown_parameter`).
- Animated effects use `FxCtx { width, height, frame, time, animate }` and are deterministic for a given frame/time.

## Grade (after effects)

`Grade` in `crates/glyph-effects/src/grade.rs`:

- `levels: Option<Levels { in_black, in_white, gamma, out_black, out_white }>` (0–255 inputs, gamma multiplier).
- `curve: Option<Curve>` — piecewise tone curve through control points (CPU only; the GPU grade refuses curves and falls back).
- `saturation` (percent, 100 = unchanged) and `hue` (degrees) in HSL space.
- `greyscale`, `overlay` colour and `overlay_opacity`.
- The text layer (`TextLayer`: text, font, size, position, colour, shadow/outline) is applied last.

## CPU and GPU implementations

CPU logic lives in `crates/glyph-effects/src/passes.rs` (effects) and `grade.rs`. GPU shaders in `shaders/post/` mirror the grade pass exactly (`grade.wgsl`) and provide standalone GPU versions of blur, chromatic, glitch, halftone, pixelate, threshold and vignette/scanlines; only the grade pass is currently wired into the render pipeline (see `docs/GPU_INTEROP.md`).

## Tests

- `tests/suite/tests/flow.rs` and `render.rs` exercise post effects through the pipeline and tier gating.
- Golden images (`tests/golden/`) cover the 91 modes at default settings with no post effects enabled.
- `tests/suite/tests/export.rs` exports with effects enabled and re-probes the produced files.
