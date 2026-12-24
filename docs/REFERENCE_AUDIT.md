# Reference Audit — ASCII Magic (ascii-magic.com)

Audited on 2026-12-24 from the public documentation Markdown published by the
reference product. Each page is also readable by appending `.md` to its URL.

| Page | URL | What was taken from it |
|---|---|---|
| Docs index | https://www.ascii-magic.com/docs | Feature overview, catalog counts |
| Core concepts | https://www.ascii-magic.com/docs/concepts | State model, vocabulary, dressing |
| Styles | https://www.ascii-magic.com/docs/styles | 100 tiles, 91 render modes, 10 categories, tiers, shared parameters, ramps, dither engine, variants |
| Post effects | https://www.ascii-magic.com/docs/effects | 28 effects, fixed pipeline order, control ranges, scaling rules, Levels/Curves, text layer |
| Generative | https://www.ascii-magic.com/docs/generative | 171 presets in 10 groups, credits, generation flow, failure/refund rules |
| Export | https://www.ascii-magic.com/docs/export | 5 formats, 4 scales, ceilings, alpha rules, filenames, H.264 ladder |
| Loading media | https://www.ascii-magic.com/docs/media | Accepted formats, two-stage validation, input routes, crop/rotate, video behaviour |
| Limits and errors | https://www.ascii-magic.com/docs/limits | Numeric limits and every documented error message |
| Recipe format | https://www.ascii-magic.com/docs/recipes | `recipe:v1:` string, base64 delta JSON, PNG `tEXt` embedding, reset-then-layer semantics |
| Interface | https://www.ascii-magic.com/docs/interface | Top bar, left rail, right dock, bottom bar, on-canvas handles, shortcuts, Flow |
| Deep links | https://www.ascii-magic.com/docs/deep-links | URL parameters `r`, `recipe`, `project`, `demo` |
| MCP tools | https://www.ascii-magic.com/docs/mcp-tools | `stylize_image` / `decode_recipe` / `encode_recipe` parameters, strict key rejection |
| Free vs Pro | https://www.ascii-magic.com/docs/free-vs-pro | Tier split: 15 free modes, 16 free effects |
| Quickstart | https://www.ascii-magic.com/docs/quickstart | End-to-end expected behaviour |

The reference does **not** publish: per-mode parameter tables (only the shared
set and the effect control ranges are documented), per-tile variant counts
(except: free modes 4 each, Stippling 4, Forms 7), the 171 individual preset
prompts (only 8 real preset names are published), exact generating model, or
the internal node types of its Flow workspace. Those items are therefore
**designed for GLYPH** and marked as such in `FEATURE_MATRIX.md`.

## 1. Counts that anchor the catalogue

| Thing | Reference | GLYPH |
|---|---|---|
| Style tiles | 100 | 100 (`glyph-core::catalog::TILES`) |
| Unique render modes | 91 | 91 (`RenderMode::ALL`) |
| Categories | 10 | 10 |
| Free render modes | 15 | 15 |
| Free post effects | 16 | 16 |
| Post effects | 28 | 28 (+ Levels, Curves grades) |
| Glyph character ramp presets | 17 | 17 (`glyph_core::ramps::RAMPS`) |
| Dither algorithms | 15 (9 ordered, 2 noise, 4 diffusion) | 15 |
| Dither palettes | 15 | 15 |
| Generative preset groups | 10 | 10 |
| Generative presets | 171 | 171 (`glyph-presets`) |
| Export formats | 5 (PNG, JPG, GIF, MP4 Anim, MP4 Video) | 5 |
| Export scales | 1x–4x of source | 1x–4x of source |
| Animation loops | 3, 5, 10, 15 s | 3, 5, 10, 15 s |
| Animation frame rates | 15, 20, 24, 30, 60 | 15, 20, 24, 30, 60 |
| Video export | 30 fps, max 9000 frames | 30 fps, max 9000 frames |

## 2. Style catalogue (100 tiles, 91 modes, 10 categories)

### ASCII and Text — 6 tiles
Characters `characters` (Free), ASCII Studio `asciiStudio` (Pro), Block
`block-chars` (Free), Dots `dots` (Free), Mixed `mixed` (Free), Braille
`braille` (Free).

### Pixel and Blocks — 6 tiles
Pixel Art `pixel` (Free), Mosaic `mosaic` (Free), LEGO `lego` (Free), Voxel
`3d` (Free), Hex Mosaic `hexmosaic` (Pro), LED Matrix `ledmatrix` (Pro).

### Print and Paper — 15 tiles (all Pro)
Dither `dither` (Free), Stippling `stippling`, Risograph `risograph`, Comic
`comic`, Sketch `sketch`, Engraving `engraving`, Warhol `warhol`, Cyanotype
`blueprint`, Halftone `halftone`, Woodblock `ukiyoe`, Posterize `posterize`,
Mezzotint `mezzotint`, Pointillize `pointillize`, Crosshatch `crosshatch`,
CMYK Drops `halftonecmyk`.

### Geometric — 15 tiles
Cross `cross` (Free), Diamond `diamond` (Free), Lines `lines` (Free),
Diagonal `diagonal` (Free), Specimen `specimen`, Low Poly `lowpoly`, Droste
`droste`, Truchet `truchet`, Iso Extrude `isoextrude`, Flow Field `flowfield`,
Lattice `lattice`, Topography `topography`, Forms `forms`, Schematic
`schematic`, Neon Grid `neongrid` (Pro).

### Distort — 8 tiles (all Pro)
Smudge `smudge`, Pinch `pinch`, Spherize `spherize`, Twirl `twirl`, ZigZag
`ripple`, Ripple `zigzag`, Polar `polar`, Shear `shear`.

### Blur and Focus — 4 tiles (all Pro)
Motion Blur `motionblur`, Tilt-Shift `tiltshift`, Gaussian Blur
`gaussianblur`, Radial Blur `radialblur`.

### Glitch and Signal — 10 tiles (all Pro)
CRT Screen `crt`, Pixel Sort `pixelsort`, Forensics `forensics`, Digital
Distortion `glitch`, Datamosh `datamosh`, Lofi `lofi`, RGB Split `rgbsplit`,
Scanline `scanline`, Thermal `thermal`, Beacon `beacon`.

### Light and Colour — 11 tiles
Disco `disco` (Free), Anaglyph 3D `anaglyph`, Gradient Map `gradientmap`,
Prism `prism`, Dreamdust `dreamdust`, Light Wind `lightwind`, Kaleidoscope
`starburst`, Warpbloom `warpbloom`, Duotone `duotone`, Edge Glow `edgeglow`,
Aberration `lens` (Pro).

### Glass — 16 tiles (all Pro)
Frosted Glass `frostedglass`, Tinted Glass `stainedglass`, Shatter `shatter`,
Vitrine `vitrine`, Glass Orb `glassorb`, Fluted Glass `flutedglass`, and ten
`liquidglass` tiles pinning `glassStyle`: Cross Reeded (`cross`), Hammered
(`hammered`), Diamond Glass (`diamond`), Hexagon (`hexagon`), Ripple
(`ripple`), Ice Crackle (`crackle`), Chevron Prism (`chevron`), Seedy Bubbles
(`seedy`), Glass Pixel (`pixel`), Jello (`jello`).

### Material and Texture — 9 tiles (all Pro)
Waves `waves`, Oil Paint `oilpaint`, Watercolor `watercolor`, Chrome `chrome`,
Thin-Film `thinfilm`, Marble `marble`, Molten Metal `molten`, Crystallize
`crystallize`, Emboss `emboss`.

**Tiles are not modes.** A tile pins parameters over the mode defaults
(`glassStyle` for the ten liquid-glass tiles). Anything reading or writing
engine state keys on the mode; anything showing a picker keys on the tile.

## 3. Shared parameters (documented defaults and ranges)

| Key | Default | Range |
|---|---|---|
| `fontSize` | 11 | 3–80 |
| `charSet` | `@#S08Xx+=-;:. ` | 17 presets or custom |
| `coverage` | 100 | 0–100 |
| `bgMode` | `blur` | blur, solid, original, none |
| `bgBlur` | 8 | 0–60 |
| `brightness` | 0 | −100–100 |
| `contrast` | 100 | −100–100 (neutral is 0, so the default is a boost) |
| `invert` | false | toggle |
| `invertImage` | false | toggle |

Coverage has three family behaviours: colour-tile modes cull cells darker than
the threshold; text/geometric modes use a deterministic per-cell hash cull
(no shimmer in animation); grid-less modes ignore it.

## 4. Tone ramps (17 presets, four groups)

Classic: Standard `@#S08Xx+=-;:. `, Classic ASCII `@%#*+=-:. `, Ink
`@&$%#?*+~:. `, Minimal `█▄▀ `, Forensic (bitmap stamp path).
Blocks: `█▓▒░ `, `█▇▆▅▄▃▂▁ `, `█▛▙▟▜▚▞▘▝ `, `⣿⣷⣦⣤⣠⣄⡄⠆⠄⠂ `.
Coded: `8069453271. `, `10 `, `@#10Xx*+-. `, `WMBHAXKOQwvcr:. `.
Glyphs: `●◕◑◔○∙·. `, `█◆◼▲▼◇△▽·. `, `#ΣΔΨΩ×÷+·. `,
`ﾊﾐﾋﾂｳｼﾅﾓﾆｻﾜｵﾘｱﾎﾃﾏｹﾒｰ･ `.

## 5. Dither engine (documented ids)

Algorithms — ordered: `bayer2 bayer4 bayer8 bayer16 halftone radial linesH
linesV linesD`; noise: `whiteNoise blueNoise`; diffusion: `floyd atkinson
stucki sierraLite`.
Palettes — `mono grey4 grey8 gameboy cga0 cga1 pico8 c64 nes16 rgb3 cyberpunk
pastel riso sepia original` (the reference table's "what it is" column is
shifted by one row against the palette ids; GLYPH uses the palette ids with
their real colour definitions).

## 6. Post effects — fixed pipeline order

1. Colour overlay → greyscale
2. Blur (`advBlur`)
3. Vignette, Scan Lines, Bloom
4. Chromatic, RGB Split, CRT Curvature, Glitch, Film Grain
5. Pixelate, Halftone
6. Warps: Pinch, Spherize, Twirl, ZigZag (`ripple`), Ripple (`zigzag`), Polar, Shear
7. Reduce Noise, Diffuse, Threshold, Fragment, ASCII
8. Film Dust, Sharpen, Noise
9. Saturation and hue, Levels, Curves
10. Text layer

Character Bloom (`charBloom`) and Character Chromatic (`charChroma`) are drawn
per glyph inside glyph modes, not as frame passes. The key/label swap between
`ripple` (labelled ZigZag: amount, wavelength) and `zigzag` (labelled Ripple:
amount, ridges, radius, centre) is preserved by key.

All 28 effects and their control ranges are transcribed verbatim into
`glyph-effects` and documented in `docs/EFFECT_CATALOG.md`.

## 7. Recipes, projects, PNG metadata

- Recipe code: `recipe:v1:<base64url-agnostic, unpadded base64 of delta JSON>`,
  share link `?r=<payload>`. Delta always carries `v: 1`.
- Post effects in `pfx` are **per-property** deltas; MCP `post_fx` accepts
  `true` (enable at defaults) / `false` (disable).
- Applying a recipe is reset-then-layer (not a patch), so two recipes do not
  compound. Unknown keys are rejected on MCP settings. A Pro style on a free
  tier falls back to the free default with a notice and the rest applies.
- Every exported PNG carries the recipe in a `tEXt` chunk with keyword
  `asciimagicRecipe`; GLYPH uses the same keyword for interoperability.
- A project is the recipe plus its source.

## 8. Deduced / reverse-engineered facts

- Only `characters` reads `charSet` (documented). The Forensic ramp switches
  the renderer to a bitmap stamp path when the exact string is set.
- The glass tiles map to one `liquidglass` mode; `shaderName`-style naming is
  not documented, so GLYPH pins `glassStyle`.
- The reference exposes a subset of styles for generative rendering; all 171
  presets are credit-gated, not tier-gated.

## 9. Gaps in the public reference (designed for GLYPH, not copied)

- Per-mode parameter sets: GLYPH defines typed parameter groups per family
  (documented in `docs/RENDERING_ENGINE.md`).
- The 171 preset names/prompts: GLYPH ships authored prompts (in
  `crates/glyph-presets`); the 8 published names (Bit Press, Terminal Print,
  Heat Signature, Riso Drum, Sprite Sheet, Voxel World, Tape Static, Security
  Feed) appear with their published group.
- Flow node types: GLYPH defines a typed node graph (see `docs/FLOW_ENGINE.md`).
