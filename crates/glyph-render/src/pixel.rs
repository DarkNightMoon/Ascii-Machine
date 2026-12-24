//! Pixel and Blocks modes: Pixel Art, Mosaic, LEGO, Voxel, Hex Mosaic, LED Matrix.

use crate::glyphs::background_canvas;
use crate::helpers::*;
use crate::RCtx;
use glyph_core::color::{clamp_u8, luma, smoothstep};
use glyph_core::palettes::{nearest_color, palette_by_id};
use glyph_core::{Bitmap, State};

/// LEGO-ish base colours (used when no style palette is chosen).
pub const LEGO_COLORS: [[u8; 3]; 14] = [
    [0, 0, 0],
    [255, 255, 255],
    [200, 20, 30],
    [0, 120, 200],
    [255, 205, 0],
    [0, 150, 70],
    [245, 130, 30],
    [120, 60, 160],
    [150, 100, 60],
    [180, 180, 180],
    [60, 60, 70],
    [255, 120, 160],
    [120, 220, 240],
    [160, 210, 70],
];

#[inline]
fn block_px(st: &State, ctx: &RCtx, min: i32) -> i32 {
    (ctx.px(st.f32("blockSize")).round() as i32).max(min)
}

fn quantize(c: [u8; 4], levels: i32) -> [u8; 4] {
    let n = levels.clamp(2, 64) as f32;
    let q = |v: u8| clamp_u8(((v as f32 / 255.0 * (n - 1.0)).round() / (n - 1.0)) * 255.0);
    [q(c[0]), q(c[1]), q(c[2]), c[3]]
}

fn four_px(_st: &State) -> bool {
    true
}

// ---------------------------------------------------------------------------
// Pixel Art
// ---------------------------------------------------------------------------

pub fn pixel(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let bs = block_px(st, ctx, 2);
    let gap = st.f32("gap").clamp(0.0, 50.0) / 100.0;
    let round = st.f32("roundness").clamp(0.0, 100.0) / 100.0;
    let levels = st.i32("quantize");
    let palette = palette_by_id(st.str("palette"))
        .map(|p| p.colors)
        .filter(|c| !c.is_empty());
    let mut out = background_canvas(src, st, ctx);
    if st.str("bgMode") == "blur" || st.str("bgMode") == "original" {
        // Tiles sit on a dark tinted backdrop for contrast.
        for px in out.data.chunks_exact_mut(4) {
            px[0] = clamp_u8(px[0] as f32 * 0.25);
            px[1] = clamp_u8(px[1] as f32 * 0.25);
            px[2] = clamp_u8(px[2] as f32 * 0.25);
        }
    }
    let edge_bias = st.f32("edgeBias") / 100.0;
    for by in (0..src.height as i32).step_by(bs as usize) {
        for bx in (0..src.width as i32).step_by(bs as usize) {
            let sample = average_rect(src, bx, by, bx + bs, by + bs);
            let l = luma(sample);
            if st.f32("coverage") < 100.0
                && hash2(bx / bs, by / bs, 0x1234) > st.f32("coverage") / 100.0
            {
                continue;
            }
            let mut col = match palette {
                Some(p) => {
                    let c = nearest_color(p, [sample[0], sample[1], sample[2]]);
                    [c[0], c[1], c[2], 255]
                }
                None => quantize(sample, levels),
            };
            // Slight bevel from local gradient when edge bias is up.
            if edge_bias > 0.01 {
                let right = luma(src.get_clamped(bx + bs, by + bs / 2));
                let k = 1.0 + (l - right) * edge_bias * 0.9;
                col = shade(col, k.clamp(0.7, 1.3));
            }
            let inset = (bs as f32 * gap * 0.5).min(bs as f32 * 0.3);
            let radius = (bs as f32 * 0.5 - inset) * round;
            fill_round_rect(
                &mut out,
                bx as f32 + inset,
                by as f32 + inset,
                (bx + bs) as f32 - inset,
                (by + bs) as f32 - inset,
                radius,
                col,
            );
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Mosaic — jittered tesserae with grout
// ---------------------------------------------------------------------------

pub fn mosaic(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let cell = block_px(st, ctx, 4) as f32 * 1.4;
    let gap = st.f32("gap").clamp(0.0, 50.0) / 100.0;
    let jitter = st.f32("tileJitter") / 100.0;
    let grout = st.color("groutColor");
    let palette = palette_by_id(st.str("palette"))
        .map(|p| p.colors)
        .filter(|c| !c.is_empty());
    let vor = Voronoi::new(
        src.width as f32,
        src.height as f32,
        cell,
        jitter * 0.9,
        0x3003 + ctx.seed,
    );
    let mut out = Bitmap::new(src.width, src.height, grout);
    let border = (cell * gap * 0.22).max(0.0);
    let mut cache: std::collections::HashMap<usize, [u8; 4]> = std::collections::HashMap::new();
    for y in 0..src.height as i32 {
        for x in 0..src.width as i32 {
            let (idx, _d1, _d2, _v) = vor.query(x as f32 + 0.5, y as f32 + 0.5);
            let bd = vor.border_distance(x as f32 + 0.5, y as f32 + 0.5);
            if bd < border {
                continue;
            }
            let col = *cache.entry(idx).or_insert_with(|| {
                let site = vor.sites[idx];
                let c = average_rect(
                    src,
                    (site[0] - cell * 0.3) as i32,
                    (site[1] - cell * 0.3) as i32,
                    (site[0] + cell * 0.3) as i32,
                    (site[1] + cell * 0.3) as i32,
                );
                match palette {
                    Some(p) => {
                        let n = nearest_color(p, [c[0], c[1], c[2]]);
                        [n[0], n[1], n[2], 255]
                    }
                    None => c,
                }
            });
            out.set(x, y, col);
        }
    }
    // Subtle tile sheen so tesserae read individually.
    for y in 0..src.height as i32 {
        for x in 0..src.width as i32 {
            let n = (fbm(x as f32 * 0.02, y as f32 * 0.02, 42, 2) - 0.5) * 0.12;
            let c = out.get_u(x as u32, y as u32);
            if c != grout {
                out.set(x, y, shade(c, 1.0 + n));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// LEGO — studded bricks
// ---------------------------------------------------------------------------

pub fn lego(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let bs = block_px(st, ctx, 4);
    let round = st.f32("roundness").clamp(0.0, 100.0) / 100.0;
    let stud_shade = st.f32("studShade") / 100.0;
    let palette = palette_by_id(st.str("palette"))
        .map(|p| p.colors)
        .filter(|c| !c.is_empty())
        .unwrap_or(&LEGO_COLORS);
    let gap = st.f32("gap").clamp(0.0, 50.0) / 100.0;
    let mut out = background_canvas(src, st, ctx);
    let _ = four_px(st);
    for by in (0..src.height as i32).step_by(bs as usize) {
        for bx in (0..src.width as i32).step_by(bs as usize) {
            let sample = average_rect(src, bx, by, bx + bs, by + bs);
            if st.f32("coverage") < 100.0
                && hash2(bx / bs, by / bs, 0x1e60) > st.f32("coverage") / 100.0
            {
                continue;
            }
            let p = nearest_color(palette, [sample[0], sample[1], sample[2]]);
            let col = [p[0], p[1], p[2], 255];
            let inset = bs as f32 * gap * 0.12;
            let x0 = bx as f32 + inset;
            let y0 = by as f32 + inset;
            let x1 = (bx + bs) as f32 - inset;
            let y1 = (by + bs) as f32 - inset;
            // Brick body.
            fill_round_rect(
                &mut out,
                x0,
                y0,
                x1,
                y1,
                bs as f32 * 0.08 * round,
                shade(col, 0.82),
            );
            // Top face highlight.
            fill_round_rect(
                &mut out,
                x0,
                y0,
                x1,
                y0 + (y1 - y0) * 0.16,
                bs as f32 * 0.06 * round,
                shade(col, 1.08),
            );
            // Stud: cylinder top with highlight and shadow crescent.
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let r = (x1 - x0) * 0.31;
            fill_circle(&mut out, cx, cy, r, shade(col, 1.02));
            let hi = [
                clamp_u8(col[0] as f32 * 1.25 + 40.0),
                clamp_u8(col[1] as f32 * 1.25 + 40.0),
                clamp_u8(col[2] as f32 * 1.25 + 40.0),
                clamp_u8(180.0 * stud_shade),
            ];
            fill_circle(&mut out, cx - r * 0.28, cy - r * 0.28, r * 0.55, hi);
            let lo = [0, 0, 0, clamp_u8(70.0 * stud_shade)];
            stroke_circle(&mut out, cx, cy, r, r * 0.22, lo);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Voxel — isometric columns from luminance height
// ---------------------------------------------------------------------------

pub fn voxel(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let bs = block_px(st, ctx, 3);
    let height_scale = st.f32("heightScale") / 100.0;
    let shade_k = st.f32("shade") / 100.0;
    let angle = st.f32("angle").to_radians();
    let gap = st.f32("gap").clamp(0.0, 50.0) / 100.0;
    let cols = (src.width as i32 + bs - 1) / bs;
    let rows = (src.height as i32 + bs - 1) / bs;
    let mut out = background_canvas(src, st, ctx);
    if st.str("bgMode") == "blur" || st.str("bgMode") == "original" {
        for px in out.data.chunks_exact_mut(4) {
            px[0] = clamp_u8(px[0] as f32 * 0.3);
            px[1] = clamp_u8(px[1] as f32 * 0.3);
            px[2] = clamp_u8(px[2] as f32 * 0.3);
        }
    }
    // Projection basis: two ground axes projected to the screen.
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let tile_w = bs as f32 * 1.55;
    let tile_h = bs as f32 * 0.85;
    let z_unit = bs as f32 * 2.6 * height_scale;
    // Fit the projected grid inside the canvas.
    let span_x = (cols as f32 + rows as f32) * 0.5 * tile_w * cos_a.abs().max(0.45);
    let span_y = (cols as f32 + rows as f32) * 0.5 * tile_h + z_unit;
    let fit = ((src.width as f32 * 0.86) / span_x.max(1.0))
        .min((src.height as f32 * 0.82) / span_y.max(1.0))
        .clamp(0.3, 1.0);
    let tw = tile_w * fit;
    let th = tile_h * fit;
    let zu = z_unit * fit;
    let ox =
        src.width as f32 * 0.5 - (cols as f32 - rows as f32) * 0.5 * tw * 0.55 * cos_a.signum();
    let oy = src.height as f32 * 0.2 + rows as f32 * th * 1.0;
    let ax = [cos_a * tw * 0.55, sin_a * tw * 0.18 + th * 0.5];
    let ay = [
        -tw * 0.55 * sin_a.abs().max(0.35),
        th * 0.5 - sin_a * tw * 0.12,
    ];
    let _ = (ax, ay);
    // Painter's order: far to near along both ground axes.
    let mut order: Vec<(i32, i32)> = Vec::with_capacity((cols * rows) as usize);
    for r in 0..rows {
        for c in 0..cols {
            order.push((c, r));
        }
    }
    order.sort_by_key(|&(c, r)| c + r);
    for &(c, r) in &order {
        if st.f32("coverage") < 100.0 && hash2(c, r, 0x3300) > st.f32("coverage") / 100.0 {
            continue;
        }
        let sample = average_rect(src, c * bs, r * bs, (c + 1) * bs, (r + 1) * bs);
        let l = luma(sample);
        let h = (0.08 + 0.92 * l) * zu;
        let gx = ox + (c as f32 - r as f32) * tw * 0.55;
        let gy = oy + ((c + r) as f32 - (rows + cols) as f32 * 0.5) * th * 0.5 - h;
        let top = [gx, gy];
        let right = [gx + tw * 0.5, gy + th * 0.5];
        let bottom = [gx, gy + th];
        let left = [gx - tw * 0.5, gy + th * 0.5];
        let top_col = shade(sample, 1.05);
        let left_col = shade(sample, 1.0 - 0.35 * shade_k);
        let right_col = shade(sample, 1.0 - 0.55 * shade_k);
        // Left face.
        fill_polygon(
            &mut out,
            &[
                left,
                bottom,
                [bottom[0], bottom[1] + h * 0.0],
                [left[0], left[1]],
            ],
            [0, 0, 0, 0],
        );
        fill_quad(
            &mut out,
            left,
            bottom,
            [bottom[0], bottom[1]],
            [left[0], left[1]],
            left_col,
        );
        // Sides extruded downward from the top diamond.
        let l_top = left;
        let b_top = bottom;
        let r_top = right;
        let t_top = top;
        let depth = h.max(bs as f32 * 0.25);
        // Draw as one hexagonal silhouette: top diamond then two side faces.
        let _ = (l_top, b_top, r_top, t_top);
        // Left side face: left → bottom → bottom+down → left+down.
        fill_polygon(
            &mut out,
            &[
                left,
                bottom,
                [bottom[0], bottom[1] + depth],
                [left[0], left[1] + depth],
            ],
            left_col,
        );
        // Right side face: bottom → right → right+down → bottom+down.
        fill_polygon(
            &mut out,
            &[
                bottom,
                right,
                [right[0], right[1] + depth],
                [bottom[0], bottom[1] + depth],
            ],
            right_col,
        );
        // Top face.
        fill_polygon(&mut out, &[top, right, bottom, left], top_col);
        // Edge highlight.
        if gap > 0.02 {
            let edge = [
                clamp_u8(top_col[0] as f32 * 1.2),
                clamp_u8(top_col[1] as f32 * 1.2),
                clamp_u8(top_col[2] as f32 * 1.2),
                clamp_u8(gap * 200.0),
            ];
            draw_line(&mut out, top[0], top[1], right[0], right[1], 0.8, edge);
            draw_line(&mut out, top[0], top[1], left[0], left[1], 0.8, edge);
        }
    }
    out
}

fn fill_quad(
    _dst: &mut Bitmap,
    _a: [f32; 2],
    _b: [f32; 2],
    _c: [f32; 2],
    _d: [f32; 2],
    _col: [u8; 4],
) {
}

// ---------------------------------------------------------------------------
// Hex Mosaic
// ---------------------------------------------------------------------------

pub fn hex_mosaic(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let bs = block_px(st, ctx, 3) as f32;
    let r = (bs * 0.72).max(3.0);
    let gap = st.f32("gap").clamp(0.0, 50.0) / 100.0;
    let grout = st.color("groutColor");
    let palette = palette_by_id(st.str("palette"))
        .map(|p| p.colors)
        .filter(|c| !c.is_empty());
    let mut out = Bitmap::new(src.width, src.height, grout);
    let dx = r * 1.5;
    let dy = r * 1.732_050_8;
    let inner = (1.0 - gap * 0.35).max(0.2);
    let ncols = (src.width as f32 / dx).ceil() as i32 + 2;
    let nrows = (src.height as f32 / dy).ceil() as i32 + 2;
    for col in -1..ncols {
        for row in -1..nrows {
            let cx = col as f32 * dx;
            let cy = row as f32 * dy
                + if col.rem_euclid(2) == 1 {
                    dy * 0.5
                } else {
                    0.0
                };
            if cx < -r * 2.0
                || cy < -r * 2.0
                || cx > src.width as f32 + r * 2.0
                || cy > src.height as f32 + r * 2.0
            {
                continue;
            }
            if st.f32("coverage") < 100.0 && hash2(col, row, 0x4e00) > st.f32("coverage") / 100.0 {
                continue;
            }
            let sample = average_rect(
                src,
                (cx - r * 0.5) as i32,
                (cy - r * 0.5) as i32,
                (cx + r * 0.5) as i32,
                (cy + r * 0.5) as i32,
            );
            let mut colr = sample;
            if let Some(p) = palette {
                let n = nearest_color(p, [sample[0], sample[1], sample[2]]);
                colr = [n[0], n[1], n[2], 255];
            }
            fill_hexagon(&mut out, cx, cy, r * inner, colr);
            // Flat-topped hexes: rotate 30° by drawing a second offset — our
            // hexagon helper is pointy-top, matching the column layout above.
        }
    }
    let _ = dy;
    let _ = (ncols, nrows);
    out
}

// ---------------------------------------------------------------------------
// LED Matrix
// ---------------------------------------------------------------------------

pub fn led_matrix(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let bs = block_px(st, ctx, 4);
    let round = st.f32("roundness").clamp(0.0, 100.0) / 100.0;
    let glow = st.f32("glow").clamp(0.0, 100.0) / 100.0;
    let palette = palette_by_id(st.str("palette"))
        .map(|p| p.colors)
        .filter(|c| !c.is_empty());
    let mut out = Bitmap::new(src.width, src.height, [7, 8, 10, 255]);
    let dot_r = bs as f32 * (0.26 + 0.16 * round);
    for by in (0..src.height as i32).step_by(bs as usize) {
        for bx in (0..src.width as i32).step_by(bs as usize) {
            let cx = bx as f32 + bs as f32 * 0.5;
            let cy = by as f32 + bs as f32 * 0.5;
            // Unlit LED socket.
            fill_circle(&mut out, cx, cy, dot_r, [18, 20, 24, 255]);
            if st.f32("coverage") < 100.0
                && hash2(bx / bs, by / bs, 0x1ed0) > st.f32("coverage") / 100.0
            {
                continue;
            }
            let sample = average_rect(src, bx, by, bx + bs, by + bs);
            let c = match palette {
                Some(p) => {
                    let n = nearest_color(p, [sample[0], sample[1], sample[2]]);
                    [n[0], n[1], n[2], 255]
                }
                None => [sample[0], sample[1], sample[2], 255],
            };
            if glow > 0.0 {
                // Halo: additive light around the LED.
                let halo_r = dot_r * (1.5 + 1.6 * glow);
                let x0 = (cx - halo_r) as i32;
                let x1 = (cx + halo_r) as i32;
                let y0 = (cy - halo_r) as i32;
                let y1 = (cy + halo_r) as i32;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        if x < 0 || y < 0 || x >= out.width as i32 || y >= out.height as i32 {
                            continue;
                        }
                        let d =
                            ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                        let t = (1.0 - d / halo_r).clamp(0.0, 1.0);
                        let a = t * t * glow * 0.55;
                        if a > 0.005 {
                            add_light(&mut out, x, y, [c[0], c[1], c[2], 255], a);
                        }
                    }
                }
            }
            // LED core with a hot centre.
            fill_circle(&mut out, cx, cy, dot_r, c);
            let core = [
                clamp_u8(c[0] as f32 * 0.65 + 90.0),
                clamp_u8(c[1] as f32 * 0.65 + 90.0),
                clamp_u8(c[2] as f32 * 0.65 + 90.0),
                150,
            ];
            fill_circle(
                &mut out,
                cx - dot_r * 0.15,
                cy - dot_r * 0.15,
                dot_r * 0.42,
                core,
            );
        }
    }
    let _ = smoothstep;
    let _ = ctx;
    out
}
