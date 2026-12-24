//! Character-grid modes: Characters, ASCII Studio, Block, Dots, Mixed, Braille.

use crate::helpers::*;
use crate::{CharFxParams, RCtx};
use glyph_core::color::{clamp_u8, luma};
use glyph_core::font::GlyphAtlas;
use glyph_core::ramps::{is_forensic_ramp, ramp_char, ramp_index};
use glyph_core::{Bitmap, State};

/// Grid geometry derived from `fontSize`.
#[derive(Clone, Copy, Debug)]
pub struct CellGrid {
    pub cw: f32,
    pub ch: f32,
    pub cols: i32,
    pub rows: i32,
}

impl CellGrid {
    pub fn new(st: &State, w: i32, h: i32) -> Self {
        let font = st.f32("fontSize").clamp(3.0, 80.0);
        let cw = (font * 0.62).max(2.0);
        let ch = font.max(3.0);
        Self {
            cw,
            ch,
            cols: (w as f32 / cw).ceil() as i32,
            rows: (h as f32 / ch).ceil() as i32,
        }
    }
}

/// Deterministic coverage cull for text and geometric modes: a cell is kept
/// when its hash is under the coverage threshold (no shimmer in animation).
#[inline]
pub fn covered(st: &State, cx: i32, cy: i32) -> bool {
    let cov = st.f32("coverage").clamp(0.0, 100.0);
    if cov >= 100.0 {
        return true;
    }
    hash2(cx, cy, 0x0c0f_eeee) < cov / 100.0
}

/// Base canvas for grid modes according to `bgMode`.
pub fn background_canvas(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let w = src.width as i32;
    let h = src.height as i32;
    match st.str("bgMode") {
        "solid" => Bitmap::new(src.width, src.height, st.color("bgColor")),
        "original" => {
            let mut b = src.clone();
            // Slightly dimmed so the foreground reads clearly.
            for px in b.data.chunks_exact_mut(4) {
                px[0] = clamp_u8(px[0] as f32 * 0.55);
                px[1] = clamp_u8(px[1] as f32 * 0.55);
                px[2] = clamp_u8(px[2] as f32 * 0.55);
            }
            b
        }
        "none" => Bitmap::new(src.width, src.height, [0, 0, 0, 0]),
        _ => {
            let radius = st.f32("bgBlur").max(0.0) * ctx.scale().min(2.0);
            if radius < 0.5 {
                src.clone()
            } else {
                glyph_effects::blurs::fast_blur(src, radius)
            }
        }
    }
    .crop(0, 0, w as u32, h as u32)
}

/// Composite a glyph layer over the background, applying the per-glyph
/// Character Bloom and Character Chromatic effects when enabled.
pub fn composite_grid(base: &mut Bitmap, layer: &Bitmap, cfx: &CharFxParams, ctx: &RCtx) {
    if let Some(b) = cfx.bloom {
        let radius = ctx.px(b.radius);
        let glow = glyph_effects::charfx::char_bloom(layer, b.threshold, radius, b.intensity);
        glyph_effects::charfx::composite_glyph_layer(base, layer, Some(&glow), radius, b.intensity);
    } else {
        base.blit(layer, 0, 0);
    }
    if let Some(c) = cfx.chroma {
        let fringed = glyph_effects::charfx::char_chroma(layer, ctx.px(c.offset), c.angle);
        base.blit(&fringed, 0, 0);
    }
}

/// Apply the per-glyph effects to a finished glyph layer and return it.
fn finish(base: &mut Bitmap, layer: &Bitmap, cfx: &CharFxParams, ctx: &RCtx) {
    if let Some(chroma) = &cfx.chroma {
        if cfx.bloom.is_none() {
            // Chroma only: base + chroma-adjusted layer.
            let fringed =
                glyph_effects::charfx::char_chroma(layer, ctx.px(chroma.offset), chroma.angle);
            base.blit(&fringed, 0, 0);
            return;
        }
    }
    composite_grid(base, layer, cfx, ctx);
}

#[inline]
fn cell_avg(src: &Bitmap, x0: i32, y0: i32, x1: i32, y1: i32) -> [u8; 4] {
    average_rect(src, x0, y0, x1, y1)
}

#[inline]
fn sub_luma(src: &Bitmap, x: i32, y: i32) -> f32 {
    luma(src.get_clamped(x, y))
}

/// Map a 16-bit 2×2 quad mask to the matching block-element character.
pub const BLOCK_CHARS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

// ---------------------------------------------------------------------------
// Characters
// ---------------------------------------------------------------------------

pub fn characters(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut base = background_canvas(src, st, ctx);
    let mut layer = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let grid = CellGrid::new(st, ctx.w, ctx.h);
    let atlas = GlyphAtlas::shared();
    let font = st.f32("fontSize").clamp(3.0, 80.0);
    let chars = st.string("charSet");
    let forensic = is_forensic_ramp(&chars);
    let ramp = if forensic {
        "▖▄█".to_string()
    } else if chars.is_empty() {
        "@#S08Xx+=-;:. ".to_string()
    } else {
        chars.clone()
    };
    let fg = st.color("fgColor");
    let mono = is_mono_mode(st);
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            if !covered(st, cx, cy) {
                continue;
            }
            let x0 = (cx as f32 * grid.cw) as i32;
            let y0 = (cy as f32 * grid.ch) as i32;
            let x1 = ((cx as f32 + 1.0) * grid.cw).ceil() as i32;
            let y1 = ((cy as f32 + 1.0) * grid.ch).ceil() as i32;
            let sample = cell_avg(src, x0, y0, x1, y1);
            let l = luma(sample);
            if forensic {
                // Bitmap stamp path: four quadrant samples choose a block stamp.
                let mx = (x0 + x1) / 2;
                let my = (y0 + y1) / 2;
                let q = [
                    (sub_luma(src, (x0 + mx) / 2, (y0 + my) / 2) > 0.5) as u32,
                    (sub_luma(src, (mx + x1) / 2, (y0 + my) / 2) > 0.5) as u32,
                    (sub_luma(src, (x0 + mx) / 2, (my + y1) / 2) > 0.5) as u32,
                    (sub_luma(src, (mx + x1) / 2, (my + y1) / 2) > 0.5) as u32,
                ];
                let mask = q[0] | (q[1] << 1) | (q[2] << 2) | (q[3] << 3);
                let ch = BLOCK_CHARS[mask as usize];
                if ch != ' ' {
                    let col = if mono { fg } else { [fg[0], fg[1], fg[2], 255] };
                    atlas.draw_cell(
                        &mut layer,
                        ch,
                        x0 as f32,
                        y0 as f32,
                        grid.cw,
                        grid.ch,
                        font * 1.05,
                        col,
                    );
                }
                continue;
            }
            let ch = ramp_char(&ramp, l);
            if ch == ' ' {
                continue;
            }
            let col = paint_color(st, sample, Some(fg));
            atlas.draw_cell(
                &mut layer, ch, x0 as f32, y0 as f32, grid.cw, grid.ch, font, col,
            );
        }
    }
    finish(&mut base, &layer, &ctx.char_fx, ctx);
    base
}

// ---------------------------------------------------------------------------
// ASCII Studio — structure-aware: edge orientation picks the glyph, flat areas
// use density shading.
// ---------------------------------------------------------------------------

pub fn ascii_studio(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut base = background_canvas(src, st, ctx);
    let mut layer = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let grid = CellGrid::new(st, ctx.w, ctx.h);
    let atlas = GlyphAtlas::shared();
    let font = st.f32("fontSize").clamp(3.0, 80.0);
    let fg = st.color("fgColor");
    let edge_chars: Vec<char> = {
        let s = st.string("edgeChars");
        let v: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        if v.len() >= 4 {
            v
        } else {
            vec!['/', '\\', '|', '-']
        }
    };
    // Shade ladder for flat areas, darkest → brightest.
    let shade = [' ', '░', '▒', '▓', '█'];
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            if !covered(st, cx, cy) {
                continue;
            }
            let x0 = cx as f32 * grid.cw;
            let y0 = cy as f32 * grid.ch;
            let x1 = x0 + grid.cw;
            let y1 = y0 + grid.ch;
            let sample = cell_avg(
                src,
                x0 as i32,
                y0 as i32,
                x1.ceil() as i32,
                y1.ceil() as i32,
            );
            let l = luma(sample);
            // Structure tensor inside the cell.
            let (mx, my) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
            let _ = (mx, my);
            let mxi = ((x0 + x1) * 0.5) as i32;
            let myi = ((y0 + y1) * 0.5) as i32;
            let s = |dx: i32, dy: i32| sub_luma(src, mxi + dx, myi + dy);
            let gx = (s(-1, -1) + 2.0 * s(-1, 0) + s(-1, 1)) - (s(1, -1) + 2.0 * s(1, 0) + s(1, 1));
            let gy = (s(-1, -1) + 2.0 * s(0, -1) + s(1, -1)) - (s(-1, 1) + 2.0 * s(0, 1) + s(1, 1));
            let mag = (gx * gx + gy * gy).sqrt();
            let (ch, col);
            if mag > 0.22 {
                // Edge direction perpendicular to the gradient; map to 4 axes.
                let ang = gy.atan2(gx); // -pi..pi
                let deg = (ang.to_degrees() + 90.0).rem_euclid(180.0); // line orientation 0..180
                let idx = if deg < 22.5 || deg >= 157.5 {
                    3 // "-"
                } else if deg < 67.5 {
                    1 // "\"
                } else if deg < 112.5 {
                    2 // "|"
                } else {
                    0 // "/"
                };
                ch = edge_chars[idx];
                let boost = 1.15;
                col = paint_color(st, shade_color(sample, boost), Some(st.color("fgColor")));
            } else {
                ch = shade[((l * shade.len() as f32).floor() as usize).min(shade.len() - 1)];
                col = paint_color(st, sample, Some(fg));
            }
            if ch != ' ' {
                atlas.draw_cell(&mut layer, ch, x0, y0, grid.cw, grid.ch, font, col);
            }
        }
    }
    finish(&mut base, &layer, &ctx.char_fx, ctx);
    base
}

fn shade_color(c: [u8; 4], k: f32) -> [u8; 4] {
    shade(c, k)
}

// ---------------------------------------------------------------------------
// Block — quadrant block characters from 2×2 sub-samples
// ---------------------------------------------------------------------------

pub fn block_chars(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut base = background_canvas(src, st, ctx);
    let mut layer = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let grid = CellGrid::new(st, ctx.w, ctx.h);
    let atlas = GlyphAtlas::shared();
    let font = st.f32("fontSize").clamp(3.0, 80.0);
    let fg = st.color("fgColor");
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            if !covered(st, cx, cy) {
                continue;
            }
            let x0 = (cx as f32 * grid.cw) as i32;
            let y0 = (cy as f32 * grid.ch) as i32;
            let x1 = ((cx as f32 + 1.0) * grid.cw).ceil() as i32;
            let y1 = ((cy as f32 + 1.0) * grid.ch).ceil() as i32;
            let sample = cell_avg(src, x0, y0, x1, y1);
            // Threshold relative to the cell average so contrast is preserved.
            let mean = luma(sample);
            let mx = (x0 + x1) / 2;
            let my = (y0 + y1) / 2;
            let q = [
                sub_luma(src, (x0 + mx) / 2, (y0 + my) / 2) > mean,
                sub_luma(src, (mx + x1) / 2, (y0 + my) / 2) > mean,
                sub_luma(src, (x0 + mx) / 2, (my + y1) / 2) > mean,
                sub_luma(src, (mx + x1) / 2, (my + y1) / 2) > mean,
            ];
            let mask = q[0] as usize
                | ((q[1] as usize) << 1)
                | ((q[2] as usize) << 2)
                | ((q[3] as usize) << 3);
            let ch = if mean < 0.98 && mean > 0.02 && mask == 0 && mean > 0.5 {
                BLOCK_CHARS[15]
            } else {
                BLOCK_CHARS[mask]
            };
            if ch == ' ' {
                continue;
            }
            let col = paint_color(st, sample, Some(fg));
            atlas.draw_cell(
                &mut layer,
                ch,
                x0 as f32,
                y0 as f32,
                grid.cw,
                grid.ch,
                font * 1.02,
                col,
            );
        }
    }
    finish(&mut base, &layer, &ctx.char_fx, ctx);
    base
}

// ---------------------------------------------------------------------------
// Dots — dot matrix sized by luminance
// ---------------------------------------------------------------------------

pub fn dots(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut base = background_canvas(src, st, ctx);
    let mut layer = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let grid = CellGrid::new(st, ctx.w, ctx.h);
    let fg = st.color("fgColor");
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            if !covered(st, cx, cy) {
                continue;
            }
            let x0 = (cx as f32 * grid.cw) as i32;
            let y0 = (cy as f32 * grid.ch) as i32;
            let x1 = ((cx as f32 + 1.0) * grid.cw).ceil() as i32;
            let y1 = ((cy as f32 + 1.0) * grid.ch).ceil() as i32;
            let sample = cell_avg(src, x0, y0, x1, y1);
            let l = luma(sample);
            let min_dim = grid.cw.min(grid.ch);
            let r = (0.08 + 0.46 * l.sqrt()) * min_dim;
            let color = paint_color(st, sample, Some(fg));
            fill_circle(
                &mut layer,
                x0 as f32 + grid.cw * 0.5,
                y0 as f32 + grid.ch * 0.5,
                r,
                color,
            );
        }
    }
    finish(&mut base, &layer, &ctx.char_fx, ctx);
    base
}

// ---------------------------------------------------------------------------
// Mixed — local variance chooses between a character and a dot
// ---------------------------------------------------------------------------

pub fn mixed(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut base = background_canvas(src, st, ctx);
    let mut layer = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let grid = CellGrid::new(st, ctx.w, ctx.h);
    let atlas = GlyphAtlas::shared();
    let font = st.f32("fontSize").clamp(3.0, 80.0);
    let ramp = {
        let s = st.string("charSet");
        if s.is_empty() {
            "@#S08Xx+=-;:. ".to_string()
        } else {
            s
        }
    };
    let fg = st.color("fgColor");
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            if !covered(st, cx, cy) {
                continue;
            }
            let x0 = (cx as f32 * grid.cw) as i32;
            let y0 = (cy as f32 * grid.ch) as i32;
            let x1 = ((cx as f32 + 1.0) * grid.cw).ceil() as i32;
            let y1 = ((cy as f32 + 1.0) * grid.ch).ceil() as i32;
            let sample = cell_avg(src, x0, y0, x1, y1);
            let l = luma(sample);
            // Variance over the four quadrants.
            let mx = (x0 + x1) / 2;
            let my = (y0 + y1) / 2;
            let q = [
                sub_luma(src, (x0 + mx) / 2, (y0 + my) / 2),
                sub_luma(src, (mx + x1) / 2, (y0 + my) / 2),
                sub_luma(src, (x0 + mx) / 2, (my + y1) / 2),
                sub_luma(src, (mx + x1) / 2, (my + y1) / 2),
            ];
            let m = (q[0] + q[1] + q[2] + q[3]) * 0.25;
            let var =
                ((q[0] - m).powi(2) + (q[1] - m).powi(2) + (q[2] - m).powi(2) + (q[3] - m).powi(2))
                    * 0.25;
            let col = paint_color(st, sample, Some(fg));
            if var > 0.012 {
                let ch = ramp_char(&ramp, l);
                if ch != ' ' {
                    atlas.draw_cell(
                        &mut layer, ch, x0 as f32, y0 as f32, grid.cw, grid.ch, font, col,
                    );
                }
            } else {
                let min_dim = grid.cw.min(grid.ch);
                let r = (0.1 + 0.45 * l.sqrt()) * min_dim;
                fill_circle(
                    &mut layer,
                    x0 as f32 + grid.cw * 0.5,
                    y0 as f32 + grid.ch * 0.5,
                    r,
                    col,
                );
            }
        }
    }
    finish(&mut base, &layer, &ctx.char_fx, ctx);
    base
}

// ---------------------------------------------------------------------------
// Braille — 2×4 dot matrix encoded in U+2800..U+28FF
// ---------------------------------------------------------------------------

pub fn braille(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut base = background_canvas(src, st, ctx);
    let mut layer = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let grid = CellGrid::new(st, ctx.w, ctx.h);
    let atlas = GlyphAtlas::shared();
    let font = st.f32("fontSize").clamp(3.0, 80.0);
    let fg = st.color("fgColor");
    // Dot bit positions for the 2×4 sub-grid: (col,row) → bit index.
    const BITS: [[u32; 4]; 2] = [[0, 1, 2, 6], [3, 4, 5, 7]];
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            if !covered(st, cx, cy) {
                continue;
            }
            let x0 = (cx as f32 * grid.cw) as i32;
            let y0 = (cy as f32 * grid.ch) as i32;
            let x1 = ((cx as f32 + 1.0) * grid.cw).ceil() as i32;
            let y1 = ((cy as f32 + 1.0) * grid.ch).ceil() as i32;
            let sample = cell_avg(src, x0, y0, x1, y1);
            let mut bits = 0u32;
            let dx = (x1 - x0).max(1) as f32;
            let dy = (y1 - y0).max(1) as f32;
            for (sx, row) in BITS.iter().enumerate() {
                for (sy, bit) in row.iter().enumerate() {
                    let px = x0 + ((sx as f32 + 0.5) * dx * 0.5) as i32;
                    let py = y0 + ((sy as f32 + 0.5) * dy * 0.25) as i32;
                    // Blue-noise dither keeps the density familiar in flat areas.
                    let l = sub_luma(src, px, py);
                    let t = blue_noise_at(px, py) * 0.25 + 0.125;
                    if l > t {
                        bits |= 1 << bit;
                    }
                }
            }
            if bits == 0 {
                continue;
            }
            if let Some(ch) = char::from_u32(0x2800 + bits) {
                let col = paint_color(st, sample, Some(fg));
                atlas.draw_cell(
                    &mut layer,
                    ch,
                    x0 as f32,
                    y0 as f32,
                    grid.cw,
                    grid.ch,
                    font * 1.08,
                    col,
                );
            }
        }
    }
    finish(&mut base, &layer, &ctx.char_fx, ctx);
    base
}

/// Shared ramp index helper (exposed for tests).
pub fn char_for_luma(chars: &str, l: f32) -> char {
    ramp_char(chars, l)
}

pub fn ramp_pos(chars: &str, l: f32) -> usize {
    ramp_index(chars, l)
}
