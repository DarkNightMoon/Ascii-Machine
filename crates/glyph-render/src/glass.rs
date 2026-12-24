//! Glass render modes: frosted_glass, stained_glass, shatter, vitrine,
//! glass_orb, fluted_glass and liquid_glass (with the ten `glassStyle` shapes).

use crate::helpers::*;
use crate::RCtx;
use glyph_core::{luma, Bitmap, State};

fn tint(st: &State, c: [u8; 4], amount: f32) -> [u8; 4] {
    let t = st.color("tintColor");
    let k = amount.clamp(0.0, 1.0);
    [
        (c[0] as f32 * (1.0 - k) + t[0] as f32 * k) as u8,
        (c[1] as f32 * (1.0 - k) + t[1] as f32 * k) as u8,
        (c[2] as f32 * (1.0 - k) + t[2] as f32 * k) as u8,
        c[3],
    ]
}

pub fn frosted_glass(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let frost = st.f32("frost") / 100.0;
    let blur = glyph_effects::blurs::gaussian_blur(src, (frost * 18.0 + 0.5) * ctx.scale());
    let tint_amt = st.f32("tintAmount") / 100.0 * 0.4;
    let spec = st.f32("specular") / 100.0;
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    for y in 0..h {
        for x in 0..w {
            let c = blur.get_u(x, y);
            let mut c = tint(st, c, tint_amt);
            // Frosted grain.
            let n = (hash2(x, y, 41) - 0.5) * (10.0 + 40.0 * frost);
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 + n).clamp(0.0, 255.0) as u8;
            }
            // Soft diagonal sheen.
            let sheen = (((x as f32 + y as f32) / (w + h) as f32 * 3.0).sin() * 0.5 + 0.5)
                .powf(4.0)
                * spec
                * 40.0;
            let edge = if x < 2 || y < 2 || x >= w - 2 || y >= h - 2 {
                spec * 90.0
            } else {
                0.0
            };
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 + sheen + edge).clamp(0.0, 255.0) as u8;
            }
            out.set(x, y, c);
        }
    }
    out
}

pub fn stained_glass(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let facet = (st.f32("facetSize") * 1.4 * ctx.scale()).max(6.0);
    let seed = st.i32("seed") as u32 + 13;
    let vor = Voronoi::new(w as f32, h as f32, facet, 0.9, seed);
    let lead = (st.f32("bevel") / 100.0 * 3.0 + 1.0) * ctx.scale();
    let tint_amt = st.f32("tintAmount") / 100.0 * 0.25;
    let disp = st.f32("dispersion") / 100.0 * 6.0 * ctx.scale();
    let mut cache: Vec<[u8; 4]> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (idx, _d1, d2, v) = vor.query(x as f32 + 0.5, y as f32 + 0.5);
            if cache.len() <= idx {
                cache.resize(idx + 1, [0, 0, 0, 255]);
            }
            if cache[idx][3] == 0 {
                let site = [x as f32 + v[0], y as f32 + v[1]];
                let mut sm = src.get_clamped(site[0] as i32, site[1] as i32);
                // Stained glass is saturated: keep hue, push saturation.
                let l = luma(sm);
                for v in sm.iter_mut().take(3) {
                    *v = (l + (*v as f32 - l) * 1.7).clamp(0.0, 255.0) as u8;
                }
                // Facet tilt shading.
                let shade = 0.82 + 0.3 * hash2(idx as i32, 7, seed);
                sm = [
                    (sm[0] as f32 * shade) as u8,
                    (sm[1] as f32 * shade) as u8,
                    (sm[2] as f32 * shade) as u8,
                    255,
                ];
                cache[idx] = tint(st, sm, tint_amt);
            }
            let mut c = cache[idx];
            // Light dispersion toward the lead lines.
            if disp > 0.0 && d2 < lead + disp {
                let f = 1.0 - ((d2 - lead) / disp).clamp(0.0, 1.0);
                c[0] = (c[0] as f32 + 40.0 * f).min(255.0) as u8;
            }
            let border = (d2 - lead * 0.5).max(0.0);
            let a = (border / (lead * 0.5).max(0.5)).clamp(0.0, 1.0);
            let c = [
                (c[0] as f32 * a) as u8,
                (c[1] as f32 * a) as u8,
                (c[2] as f32 * a) as u8,
                255,
            ];
            out.set(x, y, c);
        }
    }
    out
}

pub fn shatter(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [8, 8, 12, 255]);
    let frags = st.i32("fragments").clamp(2, 64);
    let reach = ctx.w.min(ctx.h) as f32 * 0.5;
    let cell = (reach / (frags as f32).sqrt()).max(6.0);
    let seed = st.i32("seed") as u32 + 29;
    let vor = Voronoi::new(w as f32, h as f32, cell, 1.0, seed);
    let bevel = st.f32("bevel") / 100.0;
    let spec = st.f32("specular") / 100.0;
    let cx = st.f32("centerX") / 100.0 * w as f32;
    let cy = st.f32("centerY") / 100.0 * h as f32;
    let mut cache: Vec<([f32; 2], f32, f32)> = Vec::new(); // offset, brightness, angle
    for y in 0..h {
        for x in 0..w {
            let (idx, _d1, d2, _v) = vor.query(x as f32 + 0.5, y as f32 + 0.5);
            if cache.len() <= idx {
                cache.resize(idx + 1, ([0.0, 0.0], 1.0, 0.0));
            }
            if cache[idx].1 == 1.0 && cache[idx].0 == [0.0, 0.0] {
                let dirx = x as f32 - cx;
                let diry = y as f32 - cy;
                let dist = (dirx * dirx + diry * diry).sqrt().max(1.0);
                let kick = (0.2 + 0.8 * hash2(idx as i32, 3, seed)) * cell * 0.55;
                let ox = dirx / dist * kick;
                let oy = diry / dist * kick;
                let br = 0.78 + 0.45 * hash2(idx as i32, 11, seed);
                cache[idx] = ([ox, oy], br, (hash2(idx as i32, 19, seed) - 0.5) * 0.4);
            }
            let (off, br, ang) = cache[idx];
            let px = x as f32 - off[0] - cx;
            let py = y as f32 - off[1] - cy;
            let rx = (px * ang.cos() - py * ang.sin() + cx) as i32;
            let ry = (px * ang.sin() + py * ang.cos() + cy) as i32;
            let mut c = src.get_clamped(rx, ry);
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 * br).clamp(0.0, 255.0) as u8;
            }
            // Bright facet edges and a specular glint near each shard's rim.
            let lead = 1.2 + bevel * 1.6;
            if d2 < lead {
                let g = (1.0 - d2 / lead) * (0.55 + 0.45 * spec);
                for v in c.iter_mut().take(3) {
                    *v = (*v as f32 + 200.0 * g).min(255.0) as u8;
                }
            }
            out.set(x, y, c);
        }
    }
    out
}

pub fn vitrine(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let thick = st.f32("thickness") / 100.0;
    let refr = st.f32("refraction") / 100.0;
    let spec = st.f32("specular") / 100.0;
    let tint_amt = st.f32("tintAmount") / 100.0 * 0.35;
    let bevel = st.f32("bevel") / 100.0;
    let period = (24.0 + 60.0 * thick) * ctx.scale();
    for y in 0..h {
        for x in 0..w {
            let sx = x as f32
                + ((x as f32 / period) * std::f32::consts::TAU).sin() * refr * 10.0 * ctx.scale();
            let sy = y as f32
                + ((y as f32 / (period * 1.3)) * std::f32::consts::TAU).sin()
                    * refr
                    * 3.0
                    * ctx.scale();
            let mut c = src.get_clamped(sx as i32, sy as i32);
            c = tint(st, c, tint_amt);
            let edge_x = (x as f32 / period).fract();
            let ridge =
                ((edge_x * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(12.0) * spec * 90.0;
            let edge = if x < 3 || y < 3 || x >= w - 3 || y >= h - 3 {
                bevel * 120.0
            } else {
                0.0
            };
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 + ridge + edge).min(255.0) as u8;
            }
            out.set(x, y, c);
        }
    }
    out
}

pub fn glass_orb(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    let cx = st.f32("centerX") / 100.0 * w as f32;
    let cy = st.f32("centerY") / 100.0 * h as f32;
    let rad = (st.f32("radius") / 100.0) * w.min(h) as f32 * 0.5;
    let refr = st.f32("refraction") / 100.0;
    let spec = st.f32("specular") / 100.0;
    let tint_amt = st.f32("tintAmount") / 100.0 * 0.4;
    let disp = st.f32("dispersion") / 100.0;
    let r2 = rad * rad;
    let x0 = ((cx - rad - 2.0).max(0.0)) as i32;
    let x1 = ((cx + rad + 2.0).min(w as f32 - 1.0)) as i32;
    let y0 = ((cy - rad - 2.0).max(0.0)) as i32;
    let y1 = ((cy + rad + 2.0).min(h as f32 - 1.0)) as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d2 = dx * dx + dy * dy;
            if d2 > r2 {
                continue;
            }
            let d = d2.sqrt() / rad;
            let nz = (1.0 - d * d).max(0.0).sqrt();
            let k = (1.0 - refr * (0.55 + 0.45 * nz)) * (1.0 + (1.0 - d) * 0.6);
            let sx = cx + dx * k;
            let sy = cy + dy * k;
            let fringe = disp * 6.0 * d;
            let r = src.get_clamped((sx + fringe) as i32, sy as i32);
            let g = src.get_clamped(sx as i32, sy as i32);
            let b = src.get_clamped((sx - fringe) as i32, sy as i32);
            let mut c = [r[0], g[1], b[2], 255];
            c = tint(st, c, tint_amt);
            // Rim darkening, then a sharp specular highlight.
            let rim = 1.0 - 0.35 * (d - 0.7).max(0.0) / 0.3;
            let hx = (x as f32 - (cx - rad * 0.35)) / (rad * 0.32);
            let hy = (y as f32 - (cy - rad * 0.42)) / (rad * 0.22);
            let hl = (1.0 - (hx * hx + hy * hy)).clamp(0.0, 1.0).powi(2) * spec * 230.0;
            let rimlight = (1.0 - ((d - 0.94) / 0.06).abs()).clamp(0.0, 1.0) * spec * 80.0;
            for v in c.iter_mut().take(3) {
                *v = ((*v as f32 * rim) + hl + rimlight).clamp(0.0, 255.0) as u8;
            }
            out.set(x, y, c);
        }
    }
    let _ = ctx;
    out
}

pub fn fluted_glass(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let period = (st.f32("thickness") / 100.0 * 50.0 + 8.0).max(4.0) * ctx.scale();
    let refr = st.f32("refraction") / 100.0 * period * 0.9;
    let spec = st.f32("specular") / 100.0;
    let tint_amt = st.f32("tintAmount") / 100.0 * 0.3;
    let tilt = st.f32("angle").to_radians();
    for y in 0..h {
        for x in 0..w {
            let u = (x as f32 * tilt.cos() + y as f32 * tilt.sin()) / period;
            let tri = (u.fract() - 0.5) * 2.0; // -1..1 flute profile
            let slope = tri.signum() * (1.0 - tri.abs() * 0.0);
            let sx = x as f32 + tri * refr * slope;
            let mut c = src.get_clamped(sx as i32, y);
            c = tint(st, c, tint_amt);
            // Crest highlight and trough shade.
            let crest = (1.0 - tri.abs()).powf(10.0) * spec * 110.0;
            let trough = tri.abs().powf(3.0) * 0.18;
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 * (1.0 - trough) + crest).clamp(0.0, 255.0) as u8;
            }
            out.set(x, y, c);
        }
    }
    out
}

/// Height field for the ten Liquid Glass shapes; returns a value in -1..1.
fn glass_height(style: &str, u: f32, v: f32, t: f32) -> f32 {
    // u, v are cell-local coordinates in -1..1.
    match style {
        "cross" => {
            // Cross-reeded: horizontal and vertical fluting.
            let a = (u * std::f32::consts::PI).sin();
            let b = (v * std::f32::consts::PI).sin();
            (a * b) * 1.2
        }
        "hammered" => {
            let n = value_noise(u * 2.5 + 3.0, v * 2.5 + 7.0, 1) - 0.5;
            let n2 = value_noise(u * 5.0, v * 5.0, 2) - 0.5;
            (n * 1.6 + n2 * 0.6).clamp(-1.0, 1.0)
        }
        "diamond" => {
            let d = ((u + v) * 0.5).fract().abs() - 0.5 + ((u - v) * 0.5).fract().abs() - 0.5;
            let a = (u * std::f32::consts::PI).sin();
            let b = (v * std::f32::consts::PI).sin();
            (a.abs() * b.abs() * 2.0 - 0.6 + d * 0.1) * 1.6
        }
        "hexagon" => {
            let q = (u * 1.1547).abs();
            let r = (v + u * 0.57735).abs();
            let s = (-u * 0.57735 + v).abs();
            let h = q.max(r).max(s);
            ((0.65 - h) * 2.2).clamp(-1.0, 1.0)
        }
        "ripple" => ((u * u + v * v).sqrt() * 9.0 - t * 2.0).sin(),
        "crackle" => {
            let a = (u * 4.0 + value_noise(u * 3.0, v * 3.0, 5) * 1.2)
                .fract()
                .abs();
            let b = (v * 4.0 + value_noise(u * 3.0 + 9.0, v * 3.0, 6) * 1.2)
                .fract()
                .abs();
            let e = (a * b).min(1.0);
            (1.0 - (e * 8.0).clamp(0.0, 1.0)) * 2.0 - 0.8
        }
        "chevron" => {
            let z = (v.abs() * 1.4 + u * 0.6).fract();
            ((z - 0.5) * 2.0) * 1.0
        }
        "seedy" => {
            // Small bubbles: round seed bumps on a jittered lattice.
            let jx = value_noise(u * 2.0 + 1.0, v * 2.0, 8) - 0.5;
            let jy = value_noise(u * 2.0, v * 2.0 + 4.0, 9) - 0.5;
            let d = ((u * 1.4 + jx * 0.8).fract() - 0.5).powi(2)
                + ((v * 1.4 + jy * 0.8).fract() - 0.5).powi(2);
            (0.09 - d) * 14.0
        }
        "pixel" => {
            let gx = (u * 2.0).round() / 2.0;
            let gy = (v * 2.0).round() / 2.0;
            ((gx * gx + gy * gy) * 1.2 - 0.6 + (gy * 0.5)) * 0.8
        }
        "jello" => {
            let w1 = (u * 2.2 + (t * 1.3 + v * 1.5).sin() * 0.4).sin();
            let w2 = (v * 2.6 + (t * 1.1 - u * 1.7).sin() * 0.5).sin();
            (w1 * w2) * 1.1
        }
        _ => (u * std::f32::consts::PI).sin() * (v * std::f32::consts::PI).sin(),
    }
}

pub fn liquid_glass(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let style = st.str("glassStyle");
    let cell = (st.f32("facetSize") * 2.0 * ctx.scale()).max(8.0);
    let refr = st.f32("refraction") / 100.0 * cell * 0.22;
    let spec = st.f32("specular") / 100.0;
    let tint_amt = st.f32("tintAmount") / 100.0 * 0.3;
    let frost = st.f32("frost") / 100.0;
    let bevel = st.f32("bevel") / 100.0;
    let t = ctx.t() * ctx.phase(st.f32("animSpeed"));
    let base = if frost > 0.05 {
        glyph_effects::blurs::fast_blur(src, frost * 3.0)
    } else {
        src.clone()
    };
    for y in 0..h {
        for x in 0..w {
            let cu = x as f32 / cell;
            let cv = y as f32 / cell;
            let u = cu.fract() * 2.0 - 1.0;
            let v = cv.fract() * 2.0 - 1.0;
            let e = 0.08;
            let hx = glass_height(style, u + e, v, t) - glass_height(style, u - e, v, t);
            let hy = glass_height(style, u, v + e, t) - glass_height(style, u, v - e, t);
            let sx = x as f32 + hx * refr * 4.0;
            let sy = y as f32 + hy * refr * 4.0;
            let mut c = base.get_clamped(sx as i32, sy as i32);
            c = tint(st, c, tint_amt);
            // Specular from the height gradient (light from top-left).
            let n = (-hx * 0.7 - hy * 0.7 + 1.0).clamp(0.0, 2.0);
            let hl = ((n - 1.15) * 3.0).clamp(0.0, 1.0).powi(2) * spec * 210.0;
            // Bevel edges catch light where the gradient is steep.
            let steep = ((hx * hx + hy * hy).sqrt() * 3.0 * bevel).clamp(0.0, 1.0);
            let edge = steep * spec * 60.0;
            // Cell seams give the tiled-glass read.
            let seam = if cu.fract() < 1.5 / cell || cv.fract() < 1.5 / cell {
                1.0 - 0.35 * spec
            } else {
                1.0
            };
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 * seam + hl + edge).clamp(0.0, 255.0) as u8;
            }
            out.set(x, y, c);
        }
    }
    out
}
