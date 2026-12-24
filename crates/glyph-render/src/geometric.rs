//! Geometric render modes: cross, diamond, lines, diagonal, specimen,
//! low-poly, droste, truchet, iso_extrude, flow_field, lattice, topography,
//! forms, schematic and neon_grid.

use crate::helpers::*;
use crate::RCtx;
use glyph_core::font::GlyphAtlas;
use glyph_core::{luma, Bitmap, State};

fn dark_bg(st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let bg = match st.str("bgMode") {
        "solid" => st.color("bgColor"),
        "none" => [0, 0, 0, 0],
        _ => [10, 11, 14, 255],
    };
    Bitmap::new(w, h, bg)
}

#[inline]
fn accent(st: &State) -> [u8; 4] {
    st.color("fgColor")
}

pub fn cross(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut out = dark_bg(st, ctx);
    let cell = (st.f32("cellSize") * ctx.scale()).max(4.0);
    let sw = st.f32("strokeWidth").max(0.5) * ctx.scale();
    let fg = accent(st);
    let jitter = 0.0f32;
    let pts = jittered_points(
        src.width as f32,
        src.height as f32,
        cell,
        jitter,
        st.i32("seed") as u32,
    );
    for p in pts {
        let c = paint_color(st, src.get_clamped(p[0] as i32, p[1] as i32), Some(fg));
        let l = luma(c);
        let arm = cell * (0.18 + 0.36 * l);
        draw_line(&mut out, p[0] - arm, p[1], p[0] + arm, p[1], sw, c);
        draw_line(&mut out, p[0], p[1] - arm, p[0], p[1] + arm, sw, c);
    }
    out
}

pub fn diamond(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut out = dark_bg(st, ctx);
    let cell = (st.f32("cellSize") * ctx.scale()).max(6.0);
    let sw = st.f32("strokeWidth").max(0.5) * ctx.scale();
    let fg = accent(st);
    let cols = (src.width as f32 / cell).ceil() as i32 + 1;
    let rows = (src.height as f32 / cell).ceil() as i32 + 1;
    for gy in 0..rows {
        for gx in 0..cols {
            let cx = gx as f32 * cell + if gy % 2 == 0 { 0.0 } else { cell * 0.5 };
            let cy = gy as f32 * cell * 0.866;
            let c = paint_color(st, src.get_clamped(cx as i32, cy as i32), Some(fg));
            let l = luma(c);
            let r = cell * (0.16 + 0.36 * l);
            let poly = [
                [cx, cy - r],
                [cx + r * 0.72, cy],
                [cx, cy + r],
                [cx - r * 0.72, cy],
            ];
            if l > 0.62 && !is_mono_mode(st) {
                fill_polygon(&mut out, &poly, c);
            } else {
                for i in 0..4 {
                    let a = poly[i];
                    let b = poly[(i + 1) % 4];
                    draw_line(&mut out, a[0], a[1], b[0], b[1], sw, c);
                }
            }
        }
    }
    out
}

pub fn lines(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut out = dark_bg(st, ctx);
    let spacing = (st.f32("lineSpacing") * 0.8 * ctx.scale()).max(2.5);
    let lw = st.f32("lineWidth").max(0.5) * ctx.scale();
    let fg = accent(st);
    let blur = glyph_effects::blurs::fast_blur(src, 2.0);
    let mut y = spacing * 0.5;
    while y < src.height as f32 {
        let c = blur.get_clamped(src.width as i32 / 2, y as i32);
        let l = luma(c);
        let thick = lw * (0.35 + l * 2.2);
        let col = paint_color(st, c, Some(fg));
        out.blended_rect(
            0,
            (y - thick * 0.5) as i32,
            src.width as i32,
            thick.ceil() as i32,
            col,
        );
        y += spacing;
    }
    out
}

pub fn diagonal(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let mut out = dark_bg(st, ctx);
    let spacing = (st.f32("lineSpacing") * 0.9 * ctx.scale()).max(3.0);
    let lw = st.f32("lineWidth").max(0.5) * ctx.scale();
    let ang = st.f32("angle").to_radians();
    let fg = accent(st);
    let (w, h) = (src.width as f32, src.height as f32);
    let diag = (w * w + h * h).sqrt();
    let n = (diag / spacing).ceil() as i32;
    let (ca, sa) = (ang.cos(), ang.sin());
    for i in -n..=n {
        let ox = w * 0.5 + ca * i as f32 * spacing;
        let oy = h * 0.5 + sa * i as f32 * spacing;
        let (x0, y0) = (ox - sa * diag, oy + ca * diag);
        let (x1, y1) = (ox + sa * diag, oy - ca * diag);
        let steps = 16;
        for s in 0..steps {
            let t0 = s as f32 / steps as f32;
            let t1 = (s + 1) as f32 / steps as f32;
            let px = x0 + (x1 - x0) * (t0 + t1) * 0.5;
            let py = y0 + (y1 - y0) * (t0 + t1) * 0.5;
            if px < -spacing || py < -spacing || px > w + spacing || py > h + spacing {
                continue;
            }
            let c = paint_color(st, src.get_clamped(px as i32, py as i32), Some(fg));
            let l = luma(c);
            let thick = lw * (0.3 + l * 2.0);
            draw_line(
                &mut out,
                x0 + (x1 - x0) * t0,
                y0 + (y1 - y0) * t0,
                x0 + (x1 - x0) * t1,
                y0 + (y1 - y0) * t1,
                thick,
                c,
            );
        }
    }
    out
}

pub fn specimen(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, st.color("paperColor"));
    let inkc = st.color("inkColor");
    let atlas = GlyphAtlas::shared();
    let size = (st.f32("fontSize") * 1.6).clamp(8.0, 80.0);
    let cw = size * 0.62;
    let ch = size * 1.1;
    let ramp: Vec<char> = st.str("charSet").chars().collect();
    let ramp = if ramp.is_empty() {
        vec![' ', '.', ':', '-', '=', '+', '*', '#', '%', '@']
    } else {
        ramp
    };
    let cols = (w as f32 / cw).max(1.0) as i32;
    let rows = (h as f32 / ch).max(1.0) as i32;
    for ry in 0..rows {
        for cx in 0..cols {
            let x0 = (cx as f32 * cw) as i32;
            let y0 = (ry as f32 * ch) as i32;
            let c = average_rect(src, x0, y0, x0 + cw as i32, y0 + ch as i32);
            let l = luma(c);
            let idx = (l * (ramp.len() - 1) as f32).round() as usize;
            atlas.draw_cell(
                &mut out,
                ramp[idx],
                cx as f32 * cw,
                ry as f32 * ch,
                cw,
                ch,
                size,
                inkc,
            );
        }
    }
    // Rule lines and a header bar give it the specimen-sheet character.
    let bar = (size * 0.7) as i32;
    draw_line(&mut out, 0.0, bar as f32, w as f32, bar as f32, 2.0, inkc);
    draw_line(
        &mut out,
        cw * 0.2,
        0.0,
        cw * 0.2,
        h as f32,
        1.2,
        [inkc[0], inkc[1], inkc[2], 120],
    );
    if st.bool("label") {
        atlas.draw_pen(&mut out, 'A', cw * 1.5, size * 1.2, size * 1.2, inkc);
    }
    out
}

pub fn low_poly(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let cell = (st.f32("cellSize") * 1.6 * ctx.scale()).max(10.0);
    let seed = st.i32("seed") as u32 + 3;
    let pts = jittered_points(w as f32, h as f32, cell, 0.85, seed);
    let tris = delaunay(&pts);
    let sw = st.f32("strokeWidth").max(0.5) * 0.5 * ctx.scale();
    let outline = st.f32("outline") / 100.0;
    if tris.is_empty() {
        return src.clone();
    }
    for t in tris {
        let a = pts[t[0]];
        let b = pts[t[1]];
        let c = pts[t[2]];
        let cx = (a[0] + b[0] + c[0]) / 3.0;
        let cy = (a[1] + b[1] + c[1]) / 3.0;
        let sample = src.get_clamped(cx as i32, cy as i32);
        let col = paint_color(st, sample, None);
        let l = luma(col);
        let shade = 0.9 + 0.2 * hash2(cx as i32, cy as i32, seed);
        let col = [
            ((col[0] as f32 * shade * (0.85 + 0.15 * l)).clamp(0.0, 255.0)) as u8,
            ((col[1] as f32 * shade * (0.85 + 0.15 * l)).clamp(0.0, 255.0)) as u8,
            ((col[2] as f32 * shade * (0.85 + 0.15 * l)).clamp(0.0, 255.0)) as u8,
            col[3],
        ];
        fill_triangle(&mut out, a, b, c, col);
        if outline > 0.0 {
            let oc = [
                (col[0] as f32 * (1.0 - 0.25 * outline)) as u8,
                (col[1] as f32 * (1.0 - 0.25 * outline)) as u8,
                (col[2] as f32 * (1.0 - 0.25 * outline)) as u8,
                col[3],
            ];
            draw_line(&mut out, a[0], a[1], b[0], b[1], sw.max(0.6) * outline, oc);
            draw_line(&mut out, b[0], b[1], c[0], c[1], sw.max(0.6) * outline, oc);
            draw_line(&mut out, c[0], c[1], a[0], a[1], sw.max(0.6) * outline, oc);
        }
    }
    out
}

pub fn droste(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let zoom = st.f32("zoom").max(1.0);
    let twist = st.f32("twist").to_radians();
    let cx = st.f32("centerX") / 100.0;
    let cy = st.f32("centerY") / 100.0;
    let min_dim = w.min(h) as f32;
    let ox = cx * w as f32 / min_dim;
    let oy = cy * h as f32 / min_dim;
    let scale = (zoom / 100.0).clamp(0.05, 0.9);
    let erf = 0.5f32;
    for y in 0..h {
        for x in 0..w {
            let mut tx = (x as f32 + 0.5) / min_dim - ox;
            let mut ty = (y as f32 + 0.5) / min_dim - oy;
            let mut r = (tx * tx + ty * ty).sqrt();
            let mut a = ty.atan2(tx);
            let mut k = 0;
            while r < erf && k < 14 {
                let f = r / erf;
                let na = a + twist * (1.0 - f);
                let nr = (r / scale).min(erf * 0.999);
                tx = nr * na.cos();
                ty = nr * na.sin();
                r = nr;
                a = na;
                k += 1;
            }
            let sx = (tx + ox) * min_dim;
            let sy = (ty + oy) * min_dim;
            let c = if sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < h as f32 {
                src.sample_bilinear(sx, sy)
            } else {
                [0, 0, 0, 255]
            };
            out.set(x as i32, y as i32, paint_color(st, c, None));
        }
    }
    out
}

pub fn truchet(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, st.color("paperColor"));
    let cell = (st.f32("cellSize") * ctx.scale()).max(6.0);
    let sw = st.f32("strokeWidth").max(0.5) * ctx.scale();
    let seed = st.i32("seed") as u32 + 17;
    let fg = st.color("inkColor");
    for y in 0..h {
        for x in 0..w {
            let gx = (x as f32 / cell).floor() as i32;
            let gy = (y as f32 / cell).floor() as i32;
            let fx = (x as f32 / cell) - gx as f32;
            let fy = (y as f32 / cell) - gy as f32;
            let o = hash2(gx, gy, seed) > 0.5;
            let (ax, ay) = if o { (0.0, 0.0) } else { (1.0, 0.0) };
            let (bx, by) = if o { (1.0, 1.0) } else { (0.0, 1.0) };
            let d1 = (((fx - ax).powi(2) + (fy - ay).powi(2)).sqrt() - 0.5).abs();
            let d2 = (((fx - bx).powi(2) + (fy - by).powi(2)).sqrt() - 0.5).abs();
            let d = d1.min(d2) * cell;
            // Slight colour variation per cell from the source.
            let c = src.get_u((gx as f32 * cell) as u32 % w, (gy as f32 * cell) as u32 % h);
            let l = luma(c);
            let col = paint_color(
                st,
                [
                    fg[0].saturating_add((l * 60.0) as u8),
                    fg[1].saturating_add((l * 60.0) as u8),
                    fg[2].saturating_add((l * 60.0) as u8),
                    255,
                ],
                Some(fg),
            );
            if d < sw * 0.5 {
                let a = (sw * 0.5 - d).clamp(0.0, 1.0).min(1.0);
                out.blend_coverage(x as i32, y as i32, col, a.max(0.6));
            }
        }
    }
    out
}

pub fn iso_extrude(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = dark_bg(st, ctx);
    let bs = (st.f32("blockSize") * ctx.scale()).max(4.0);
    let gap = st.f32("gap") / 100.0;
    let hs = st.f32("heightScale") / 100.0;
    let shade = st.f32("shade") / 100.0;
    let cols = (w as f32 / bs).ceil() as i32;
    let rows = (h as f32 / bs).ceil() as i32 + (bs * 0.5) as i32;
    let zu = bs * (0.4 + 1.2 * hs);
    let ue = (bs * (1.0 - gap)).max(1.0);
    let mut heights = vec![0.0f32; (cols * rows) as usize];
    let mut colours = vec![[0u8; 4]; (cols * rows) as usize];
    for r in 0..rows {
        for c in 0..cols {
            let sx = (c as f32 * bs).clamp(0.0, w as f32 - 1.0);
            let sy = ((r as f32 - 0.25) * bs).clamp(0.0, h as f32 - 1.0);
            let sample = src.get_clamped(sx as i32, sy as i32);
            let l = luma(sample);
            heights[(r * cols + c) as usize] = l;
            colours[(r * cols + c) as usize] = paint_color(st, sample, None);
        }
    }
    // Painter's order: cells furthest back (largest r+c) first.
    let mut order: Vec<(i32, i32)> = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            order.push((r, c));
        }
    }
    order.sort_by_key(|&(r, c)| std::cmp::Reverse(r + c));
    for (r, c) in order {
        let l = heights[(r * cols + c) as usize];
        let col = colours[(r * cols + c) as usize];
        let bx = c as f32 * bs - (r as f32) * 0.0;
        let by = r as f32 * bs * 0.6 - (r as f32) * 0.0;
        let hgt = l * zu;
        // Top rhombus (isometric-ish diamond).
        let top = [
            [bx + bs * 0.5, by - bs * 0.25 - hgt],
            [bx + bs, by - hgt],
            [bx + bs * 0.5, by + bs * 0.25 - hgt],
            [bx, by - hgt],
        ];
        let left = [
            [bx, by - hgt],
            [bx + bs * 0.5, by + bs * 0.25 - hgt],
            [bx + bs * 0.5, by + bs * 0.25],
            [bx, by],
        ];
        let right = [
            [bx + bs * 0.5, by + bs * 0.25 - hgt],
            [bx + bs, by - hgt],
            [bx + bs, by],
            [bx + bs * 0.5, by + bs * 0.25],
        ];
        let s = |_f: f32, k: f32| -> [u8; 4] {
            [
                (col[0] as f32 * k).clamp(0.0, 255.0) as u8,
                (col[1] as f32 * k).clamp(0.0, 255.0) as u8,
                (col[2] as f32 * k).clamp(0.0, 255.0) as u8,
                255,
            ]
        };
        let _ = ue;
        if hgt > 0.5 {
            fill_polygon(&mut out, &left, s(shade, 1.0 - 0.42 * shade));
            fill_polygon(&mut out, &right, s(shade, 1.0 - 0.62 * shade));
        }
        fill_polygon(&mut out, &top, s(shade, 1.0 + 0.08 * shade));
    }
    out
}

pub fn flow_field(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, st.color("paperColor"));
    let len = st.i32("flowLength").clamp(2, 100);
    let step = (st.f32("flowStep") * ctx.scale()).max(0.5);
    let width = st.f32("flowWidth").max(0.5) * ctx.scale();
    let seed = st.i32("seed") as u32 + 23;
    let fg = st.color("inkColor");
    let blurred = glyph_effects::blurs::fast_blur(src, 3.0);
    let cell = 18.0 * ctx.scale();
    let pts = jittered_points(w as f32, h as f32, cell, 0.9, seed);
    for p in pts {
        let mut x = p[0];
        let mut y = p[1];
        let c0 = blurred.get_clamped(x as i32, y as i32);
        let col = paint_color(st, c0, Some(fg));
        let l = luma(c0);
        let alpha = 0.25 + 0.75 * l;
        for _ in 0..len {
            let s = blurred.get_clamped(x as i32, y as i32);
            let gx = luma(blurred.get_clamped(x as i32 + 2, y as i32))
                - luma(blurred.get_clamped(x as i32 - 2, y as i32));
            let gy = luma(blurred.get_clamped(x as i32, y as i32 + 2))
                - luma(blurred.get_clamped(x as i32, y as i32 - 2));
            let mut ang = gy.atan2(gx) + std::f32::consts::FRAC_PI_2;
            if gx.abs() + gy.abs() < 0.02 {
                ang = value_noise(x * 0.01, y * 0.01, seed) * std::f32::consts::TAU;
            }
            let nx = x + ang.cos() * step;
            let ny = y + ang.sin() * step;
            if nx < 0.0 || ny < 0.0 || nx >= w as f32 || ny >= h as f32 {
                break;
            }
            let cc = paint_color(st, s, Some(fg));
            let mixed = [
                ((col[0] as f32 + cc[0] as f32) * 0.5) as u8,
                ((col[1] as f32 + cc[1] as f32) * 0.5) as u8,
                ((col[2] as f32 + cc[2] as f32) * 0.5) as u8,
                255,
            ];
            draw_line(
                &mut out,
                x,
                y,
                nx,
                ny,
                width,
                [mixed[0], mixed[1], mixed[2], (alpha * 255.0) as u8],
            );
            x = nx;
            y = ny;
        }
    }
    out
}

pub fn lattice(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = dark_bg(st, ctx);
    let cell = (st.f32("cellSize") * ctx.scale()).max(6.0);
    let ns = (st.f32("nodeSize") * ctx.scale()).max(1.0);
    let sw = st.f32("strokeWidth").max(0.5) * ctx.scale();
    let seed = st.i32("seed") as u32 + 41;
    let fg = accent(st);
    let cols = (w as f32 / cell).ceil() as i32 + 1;
    let rows = (h as f32 / cell).ceil() as i32 + 1;
    let mut nodes: Vec<([f32; 2], [u8; 4])> = Vec::new();
    for gy in 0..rows {
        for gx in 0..cols {
            let jx = (hash2(gx, gy, seed) - 0.5) * cell * 0.35;
            let jy = (hash2(gx, gy, seed ^ 77) - 0.5) * cell * 0.35;
            let x = gx as f32 * cell + jx;
            let y = gy as f32 * cell + jy;
            let c = paint_color(st, src.get_clamped(x as i32, y as i32), Some(fg));
            nodes.push(([x, y], c));
        }
    }
    for gy in 0..rows {
        for gx in 0..cols {
            let i = (gy * cols + gx) as usize;
            let a = nodes[i];
            if gx + 1 < cols {
                let b = nodes[i + 1];
                if hash2(gx, gy, seed ^ 5) > 0.25 {
                    draw_line(
                        &mut out,
                        a.0[0],
                        a.0[1],
                        b.0[0],
                        b.0[1],
                        sw,
                        [a.1[0], a.1[1], a.1[2], 150],
                    );
                }
            }
            if gy + 1 < rows {
                let b = nodes[i + cols as usize];
                if hash2(gx, gy, seed ^ 9) > 0.25 {
                    draw_line(
                        &mut out,
                        a.0[0],
                        a.0[1],
                        b.0[0],
                        b.0[1],
                        sw,
                        [a.1[0], a.1[1], a.1[2], 150],
                    );
                }
            }
            if gx + 1 < cols && gy + 1 < rows && hash2(gx, gy, seed ^ 13) > 0.7 {
                let b = nodes[i + cols as usize + 1];
                draw_line(
                    &mut out,
                    a.0[0],
                    a.0[1],
                    b.0[0],
                    b.0[1],
                    sw * 0.8,
                    [a.1[0], a.1[1], a.1[2], 110],
                );
            }
        }
    }
    for (p, c) in nodes {
        let l = luma(c);
        let r = ns * (0.6 + 0.8 * l);
        fill_circle(
            &mut out,
            p[0],
            p[1],
            r * 1.9,
            [c[0] / 5, c[1] / 5, c[2] / 5, 255],
        );
        fill_circle(&mut out, p[0], p[1], r, c);
    }
    out
}

pub fn topography(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, st.color("paperColor"));
    let interval = (st.f32("contourInterval") / 100.0).max(0.01);
    let sw = st.f32("strokeWidth").max(0.5) * 0.7 * ctx.scale();
    let seed = st.i32("seed") as u32 + 9;
    let fg = st.color("inkColor");
    let blurred = glyph_effects::blurs::fast_blur(src, 4.0);
    let scale = 6.0 * ctx.scale();
    let height = |x: f32, y: f32| -> f32 {
        let l = luma(blurred.get_clamped(x as i32 * 2, y as i32 * 2));
        let n = fbm(x / (140.0), y / (140.0), seed, 4) * 0.35;
        l * 0.75
            + n
            + (ctx.time as f32 * 0.02 * (st.f32("animSpeed") / 100.0)).rem_euclid(interval) * 0.0
    };
    for y in (0..h as i32).step_by(2) {
        for x in (0..w as i32).step_by(2) {
            let hx = height((x + 1) as f32 / scale, y as f32 / scale)
                - height((x - 1) as f32 / scale, y as f32 / scale);
            let hy = height(x as f32 / scale, (y + 1) as f32 / scale)
                - height(x as f32 / scale, (y - 1) as f32 / scale);
            let grad = (hx * hx + hy * hy).sqrt() * scale * 0.5;
            let hh = height(x as f32 / scale, y as f32 / scale) / interval;
            let f = (hh - hh.floor()).min(1.0 - (hh - hh.floor()));
            let line = f / (grad.max(0.001) * 0.5 + 0.25);
            let level = hh.floor() as i32;
            let major = level % 5 == 0;
            let col = if major {
                fg
            } else {
                [
                    fg[0].saturating_add(60),
                    fg[1].saturating_add(60),
                    fg[2].saturating_add(60),
                    255,
                ]
            };
            if line * 40.0 < sw.max(1.0) {
                let a = ((sw.max(1.0) - line * 40.0) * 0.8).clamp(0.0, 1.0);
                for dy in 0..2 {
                    for dx in 0..2 {
                        out.blend_coverage(x + dx, y + dy, col, a.max(0.55));
                    }
                }
            }
        }
    }
    let _ = st.bool("label");
    out
}

pub fn forms(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = dark_bg(st, ctx);
    let cell = (st.f32("cellSize") * 1.4 * ctx.scale()).max(8.0);
    let seed = st.i32("seed") as u32 + 7;
    let fg = accent(st);
    let cols = (w as f32 / cell).ceil() as i32 + 1;
    let rows = (h as f32 / cell).ceil() as i32 + 1;
    for gy in 0..rows {
        for gx in 0..cols {
            let cx = (gx as f32 + 0.5) * cell + (hash2(gx, gy, seed) - 0.5) * cell * 0.3;
            let cy = (gy as f32 + 0.5) * cell + (hash2(gx, gy, seed ^ 3) - 0.5) * cell * 0.3;
            let c = paint_color(st, src.get_clamped(cx as i32, cy as i32), Some(fg));
            let l = luma(c);
            let kind = (hash2(gx, gy, seed ^ 9) * 4.0).floor() as i32;
            let r = cell * (0.18 + 0.28 * l);
            match kind {
                0 => {
                    fill_circle(&mut out, cx, cy, r, [c[0], c[1], c[2], 255]);
                }
                1 => {
                    fill_triangle(
                        &mut out,
                        [cx, cy - r],
                        [cx + r, cy + r * 0.8],
                        [cx - r, cy + r * 0.8],
                        [c[0], c[1], c[2], 255],
                    );
                }
                2 => {
                    let poly = [[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]];
                    fill_polygon(&mut out, &poly, [c[0], c[1], c[2], 255]);
                }
                _ => {
                    fill_hexagon(&mut out, cx, cy, r, [c[0], c[1], c[2], 255]);
                }
            }
        }
    }
    out
}

pub fn schematic(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, st.color("paperColor"));
    let inkc = st.color("inkColor");
    let cell = (st.f32("cellSize") * 2.4 * ctx.scale()).max(16.0);
    let sw = st.f32("strokeWidth").max(0.5) * 0.6 * ctx.scale();
    let seed = st.i32("seed") as u32 + 15;
    let cols = (w as f32 / cell).ceil() as i32;
    let rows = (h as f32 / cell).ceil() as i32;
    let blur = glyph_effects::blurs::fast_blur(src, 3.0);
    let mut blocks: Vec<(i32, i32, f32)> = Vec::new();
    for gy in 0..rows {
        for gx in 0..cols {
            let l = luma(blur.get_clamped(
                ((gx as f32 + 0.5) * cell) as i32,
                ((gy as f32 + 0.5) * cell) as i32,
            ));
            if l + hash2(gx, gy, seed) * 0.25 > 0.42 {
                blocks.push((gx, gy, l));
            }
        }
    }
    for &(gx, gy, l) in &blocks {
        let x0 = gx as f32 * cell + 3.0;
        let y0 = gy as f32 * cell + 3.0;
        let x1 = (gx + 1) as f32 * cell - 3.0;
        let y1 = (gy + 1) as f32 * cell - 3.0;
        draw_line(&mut out, x0, y0, x1, y0, sw, inkc);
        draw_line(&mut out, x1, y0, x1, y1, sw, inkc);
        draw_line(&mut out, x1, y1, x0, y1, sw, inkc);
        draw_line(&mut out, x0, y1, x0, y0, sw, inkc);
        if l > 0.6 {
            draw_line(
                &mut out,
                x0 + 4.0,
                (y0 + y1) * 0.5,
                x1 - 4.0,
                (y0 + y1) * 0.5,
                sw * 0.6,
                [inkc[0], inkc[1], inkc[2], 140],
            );
        }
    }
    for a in 0..blocks.len().min(40) {
        for b in (a + 1)..blocks.len().min(40) {
            let (ax, ay, _) = blocks[a];
            let (bx, by, _) = blocks[b];
            if (ax - bx).abs() + (ay - by).abs() == 1 {
                draw_line(
                    &mut out,
                    (ax as f32 + 0.5) * cell,
                    (ay as f32 + 0.5) * cell,
                    (bx as f32 + 0.5) * cell,
                    (by as f32 + 0.5) * cell,
                    sw * 0.5,
                    [inkc[0], inkc[1], inkc[2], 130],
                );
            }
        }
    }
    out
}

pub fn neon_grid(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w as u32, ctx.h as u32);
    let mut out = Bitmap::new(w, h, [6, 2, 18, 255]);
    let horizon = (st.f32("horizon") / 100.0) * h as f32;
    let persp = (st.f32("perspective") / 100.0).clamp(0.05, 1.0);
    let glow = st.f32("glow").max(0.0) / 100.0;
    let speed = ctx.phase(st.f32("animSpeed"));
    let t = ctx.t() * speed;
    let fg = st.color("fgColor");
    let second = st.color("bgColor");
    // Sky from source gradient.
    for y in 0..h {
        for x in 0..w {
            let c = paint_color(
                st,
                src.get_u(
                    (x as f32 * 0.25) as u32 % w,
                    ((y as f32 / h as f32) * (h as f32 * 0.25)) as u32 % h,
                ),
                None,
            );
            out.set(x as i32, y as i32, [c[0], c[1], c[2], 255]);
        }
    }
    let bright = |dst: &mut Bitmap, col: [u8; 4], x0: f32, y0: f32, x1: f32, y1: f32, wd: f32| {
        draw_line(dst, x0, y0, x1, y1, wd * 3.0, [col[0], col[1], col[2], 60]);
        draw_line(dst, x0, y0, x1, y1, wd, col);
    };
    // Horizon glow line.
    bright(
        &mut out,
        [fg[0], fg[1], fg[2], 255],
        0.0,
        horizon,
        w as f32,
        horizon,
        2.0,
    );
    // Radial perspective lines fanning from the vanishing point.
    let vx = w as f32 * 0.5;
    let count = 24;
    for i in 0..=count {
        let x = (i as f32 / count as f32 - 0.5) * w as f32 * (2.0 + persp * 2.0);
        let c = if i % 2 == 0 { fg } else { second };
        bright(
            &mut out,
            c,
            vx,
            horizon,
            vx + x,
            h as f32,
            1.1 * ctx.scale(),
        );
    }
    // Horizontal receding lines.
    let rows = 18;
    for i in 0..rows {
        let f = ((i as f32 + (t * 2.0).fract()) / rows as f32).powf(2.2);
        let y = horizon + f * (h as f32 - horizon);
        if y > horizon && y < h as f32 {
            let a = (1.0 - f * 0.6) * (1.0 - glow * 0.0);
            bright(
                &mut out,
                [fg[0], fg[1], fg[2], (255.0 * a) as u8],
                0.0,
                y,
                w as f32,
                y,
                1.0 + f,
            );
        }
    }
    out
}

#[allow(dead_code)]
fn _unused(_: [u8; 4]) {}
