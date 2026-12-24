//! Print and paper render modes: dither, stippling, risograph, comic, sketch,
//! engraving, warhol, blueprint, halftone, ukiyoe, posterize, mezzotint,
//! pointillize, crosshatch and halftone_cmyk.

use crate::helpers::*;
use crate::RCtx;
use glyph_core::{luma, luma_u8, Bitmap, DitherAlgo, DitherPalette, State};

#[inline]
fn ink(st: &State) -> [u8; 4] {
    st.color("inkColor")
}

#[inline]
fn paper(st: &State) -> [u8; 4] {
    st.color("paperColor")
}

fn bayer_matrix(n: usize) -> Vec<f32> {
    let mut m = vec![0.0f32];
    let mut size = 1usize;
    while size < n {
        let ns = size * 2;
        let mut out = vec![0.0f32; ns * ns];
        for y in 0..size {
            for x in 0..size {
                let v = m[y * size + x] * 4.0;
                out[y * ns + x] = v;
                out[y * ns + x + size] = v + 2.0;
                out[(y + size) * ns + x] = v + 3.0;
                out[(y + size) * ns + x + size] = v + 1.0;
            }
        }
        m = out;
        size = ns;
    }
    let n2 = (size * size) as f32;
    m.into_iter().map(|v| (v + 0.5) / n2).collect()
}

fn ordered_threshold(algo: &str, x: i32, y: i32, scale: i32, angle_deg: f32) -> f32 {
    let s = scale.max(1);
    match algo {
        "bayer2" | "bayer4" | "bayer8" | "bayer16" => {
            let n = match algo {
                "bayer2" => 2,
                "bayer4" => 4,
                "bayer8" => 8,
                _ => 16,
            };
            let m = bayer_matrix(n);
            let gx = (x.div_euclid(s)).rem_euclid(n as i32) as usize;
            let gy = (y.div_euclid(s)).rem_euclid(n as i32) as usize;
            m[gy * n + gx]
        }
        "halftone" => {
            let ang = angle_deg.to_radians();
            let (fx, fy) = (x as f32, y as f32);
            let u = (fx * ang.cos() + fy * ang.sin()) / s as f32;
            let v = (-fx * ang.sin() + fy * ang.cos()) / s as f32;
            let du = u - u.round();
            let dv = v - v.round();
            (0.5 - (du * du + dv * dv).sqrt()).clamp(0.0, 1.0) * 0.999
        }
        "radial" => {
            let a = (y as f32).atan2(x as f32 - 160.0);
            let r = ((x as f32 - 160.0).powi(2) + (y as f32 - 120.0).powi(2)).sqrt() / s as f32;
            ((a * 6.0 + r * std::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.0, 0.999)
        }
        "linesH" => ((y / s) as f32 + 0.5).fract().clamp(0.0, 0.9999),
        "linesV" => ((x / s) as f32 + 0.5).fract().clamp(0.0, 0.9999),
        "linesD" => (((x + y) as f32 / s as f32 + 0.5).fract()).clamp(0.0, 0.9999),
        "whiteNoise" => hash2(x / s, y / s, 7).clamp(0.0, 0.9999),
        "blueNoise" => blue_noise_at(x / s, y / s).clamp(0.0, 0.9999),
        _ => 0.5,
    }
}

fn dither_colours(st: &State) -> Vec<[u8; 3]> {
    let id = st.str("ditherPalette");
    match DitherPalette::from_id(id) {
        Some(p) if !p.colors().is_empty() => p.colors().to_vec(),
        _ => vec![[0, 0, 0], [255, 255, 255]],
    }
}

fn nearest_index(pal: &[[u8; 3]], c: [f32; 3]) -> usize {
    let mut best = 0usize;
    let mut bd = f32::MAX;
    for (i, p) in pal.iter().enumerate() {
        let d = (p[0] as f32 - c[0]).powi(2)
            + (p[1] as f32 - c[1]).powi(2)
            + (p[2] as f32 - c[2]).powi(2);
        if d < bd {
            bd = d;
            best = i;
        }
    }
    best
}

pub fn dither(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let scale = (st.f32("ditherScale") * ctx.scale()).round().max(1.0) as i32;
    let strength = st.f32("ditherStrength") / 100.0;
    let angle = st.f32("ditherAngle");
    let algo_id = st.str("ditherAlgo");
    let algo = DitherAlgo::from_id(algo_id).unwrap_or(DitherAlgo::Bayer8);
    let pal = dither_colours(st);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let cols = (w as i32 + scale - 1) / scale;
    let rows = (h as i32 + scale - 1) / scale;
    let mut col_of = vec![[0u8; 3]; (cols * rows) as usize];

    let sample_colour = |cx: i32, cy: i32| -> [f32; 3] {
        let x0 = cx * scale;
        let y0 = cy * scale;
        let c = average_rect(src, x0, y0, x0 + scale, y0 + scale);
        let c = paint_color(st, c, None);
        let l = luma(c);
        let m = (l - 0.5) * 1.0 + 0.5;
        [
            m * 255.0 * 0.9 + c[0] as f32 * 0.1,
            m * 255.0 * 0.9 + c[1] as f32 * 0.1,
            m * 255.0 * 0.9 + c[2] as f32 * 0.1,
        ]
    };

    if algo.kind() == glyph_core::dither::DitherKind::Diffusion {
        let mut work: Vec<[f32; 3]> = Vec::with_capacity((cols * rows) as usize);
        for cy in 0..rows {
            for cx in 0..cols {
                work.push(sample_colour(cx, cy));
            }
        }
        let spread: &[(i32, i32, f32)] = match algo_id {
            "atkinson" => &[
                (1, 0, 1.0 / 8.0),
                (2, 0, 1.0 / 8.0),
                (-1, 1, 1.0 / 8.0),
                (0, 1, 1.0 / 8.0),
                (1, 1, 1.0 / 8.0),
                (0, 2, 1.0 / 8.0),
            ],
            "stucki" => &[
                (1, 0, 8.0 / 42.0),
                (2, 0, 4.0 / 42.0),
                (-2, 1, 2.0 / 42.0),
                (-1, 1, 4.0 / 42.0),
                (0, 1, 8.0 / 42.0),
                (1, 1, 4.0 / 42.0),
                (2, 1, 2.0 / 42.0),
                (-2, 2, 1.0 / 42.0),
                (-1, 2, 2.0 / 42.0),
                (0, 2, 4.0 / 42.0),
                (1, 2, 2.0 / 42.0),
                (2, 2, 1.0 / 42.0),
            ],
            "sierraLite" => &[(1, 0, 2.0 / 4.0), (-1, 1, 1.0 / 4.0), (0, 1, 1.0 / 4.0)],
            _ => &[
                (1, 0, 7.0 / 16.0),
                (-1, 1, 3.0 / 16.0),
                (0, 1, 5.0 / 16.0),
                (1, 1, 1.0 / 16.0),
            ],
        };
        for cy in 0..rows {
            for cx in 0..cols {
                let idx = (cy * cols + cx) as usize;
                let cur = work[idx];
                let ni = nearest_index(&pal, cur);
                col_of[idx] = pal[ni];
                let q = pal[ni];
                let err = [
                    cur[0] - q[0] as f32,
                    cur[1] - q[1] as f32,
                    cur[2] - q[2] as f32,
                ];
                for &(dx, dy, wt) in spread {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx >= 0 && ny >= 0 && nx < cols && ny < rows {
                        let j = (ny * cols + nx) as usize;
                        for k in 0..3 {
                            work[j][k] += err[k] * wt * strength;
                        }
                    }
                }
            }
        }
    } else {
        for cy in 0..rows {
            for cx in 0..cols {
                let base = sample_colour(cx, cy);
                let t = ordered_threshold(algo_id, cx * scale, cy * scale, scale, angle);
                let mut c = [0f32; 3];
                for k in 0..3 {
                    c[k] = (base[k] + (t - 0.5) * 255.0 * strength * 0.9).clamp(0.0, 255.0);
                }
                let ni = nearest_index(&pal, c);
                col_of[(cy * cols + cx) as usize] = pal[ni];
            }
        }
    }

    for y in 0..h {
        for x in 0..w {
            let c = col_of[((y as i32 / scale) * cols + (x as i32 / scale)) as usize];
            out.set(x as i32, y as i32, [c[0], c[1], c[2], 255]);
        }
    }
    out
}

pub fn stippling(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let inkc = ink(st);
    let cell = (st.f32("dotSize") * 4.0 * ctx.scale()).max(3.0);
    let density = st.f32("dotDensity") / 100.0;
    let jitter = st.f32("jitter") / 100.0;
    let seed = st.i32("seed") as u32 + 11;
    let pts = jittered_points(w as f32, h as f32, cell, jitter, seed);
    for p in pts {
        let c = src.get_clamped(p[0] as i32, p[1] as i32);
        let l = luma(c);
        let d = 1.0 - l;
        if d > 1.0 - density {
            let r = cell
                * 0.58
                * ((d - (1.0 - density)) / density)
                    .clamp(0.0, 1.0)
                    .sqrt()
                    .max(0.25);
            fill_circle(&mut out, p[0], p[1], r, inkc);
        }
    }
    out
}

pub fn risograph(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let mis = (st.f32("misregistration") / 100.0 * 5.0 * ctx.scale()).round() as i32;
    let ink_density = st.f32("inkDensity") / 100.0;
    let grain = st.f32("grain") / 100.0;
    let pink = [255, 72, 176];
    let blue = [0, 120, 200];
    for y in 0..h {
        for x in 0..w {
            let c = src.get_clamped(x as i32, y as i32);
            let r = c[0] as f32 / 255.0;
            let g = c[1] as f32 / 255.0;
            let c_amt = (1.0 - r).clamp(0.0, 1.0) * (0.75 + 0.25 * (1.0 - g));
            let g1 = hash2(x as i32, y as i32, 31);
            let n1 = if c_amt * ink_density * 1.2 > g1 {
                0.92
            } else {
                0.0
            };
            let p2 = src.get_clamped(x as i32 - mis, y as i32 + (mis / 2));
            let m2 = (1.0 - p2[1] as f32 / 255.0).clamp(0.0, 1.0);
            let g2 = hash2(x as i32, y as i32, 59);
            let n2 = if m2 * ink_density * 1.2 > g2 {
                0.92
            } else {
                0.0
            };
            let mut col = [
                paper(st)[0] as f32,
                paper(st)[1] as f32,
                paper(st)[2] as f32,
            ];
            for k in 0..3 {
                col[k] = col[k] * (1.0 - n1 * 0.85) + pink[k] as f32 * n1 * 0.85;
                col[k] = col[k] * (1.0 - n2 * 0.85) + blue[k] as f32 * n2 * 0.85;
                col[k] += (hash2(x as i32, y as i32, 77) - 0.5) * grain * 40.0;
            }
            out.set(
                x as i32,
                y as i32,
                [
                    col[0].clamp(0.0, 255.0) as u8,
                    col[1].clamp(0.0, 255.0) as u8,
                    col[2].clamp(0.0, 255.0) as u8,
                    255,
                ],
            );
        }
    }
    out
}

fn posterize_colour(c: [u8; 4], levels: i32) -> [u8; 4] {
    let n = levels.clamp(2, 32) as f32;
    let q = |v: u8| -> u8 {
        (((v as f32 / 255.0 * (n - 1.0)).round() / (n - 1.0)) * 255.0).clamp(0.0, 255.0) as u8
    };
    [q(c[0]), q(c[1]), q(c[2]), c[3]]
}

pub fn comic(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, [255, 255, 255, 255]);
    let levels = st.i32("levels").max(2);
    let edges = glyph_effects::blurs::sobel_magnitude(src);
    let outline = st.f32("outline") / 100.0;
    let cell = (6.0 * ctx.scale()).max(3.0);
    for y in 0..h {
        for x in 0..w {
            let c = posterize_colour(src.get_u(x, y), levels);
            let e = edges[(y * w + x) as usize];
            let mut col = [c[0] as f32, c[1] as f32, c[2] as f32];
            let l = luma(c);
            if l < 0.55 {
                let (gx, gy) = (x as f32 / cell, y as f32 / cell);
                let dx = gx - gx.round();
                let dy = gy - gy.round();
                let r = (0.5 - l) * 0.9;
                if (dx * dx + dy * dy).sqrt() < r {
                    col = [col[0] * 0.25, col[1] * 0.25, col[2] * 0.25];
                }
            }
            if e * outline > 0.55 {
                col = [12.0, 12.0, 14.0];
            }
            out.set(
                x as i32,
                y as i32,
                [col[0] as u8, col[1] as u8, col[2] as u8, 255],
            );
        }
    }
    out
}

pub fn sketch(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let edges = glyph_effects::blurs::sobel_magnitude(src);
    let inkc = ink(st);
    let lw = (st.f32("strokeWidth").max(0.5) * 0.5 * ctx.scale()).max(0.7);
    let hatch = st.f32("hatchAngle").to_radians();
    let spacing = (st.f32("lineSpacing") * 0.6 * ctx.scale()).max(2.0);
    let seed = st.i32("seed") as u32;
    for y in 0..h {
        for x in 0..w {
            let e = edges[(y * w + x) as usize];
            let l = luma(src.get_u(x, y));
            let wob = (value_noise(x as f32 * 0.04, y as f32 * 0.04, seed) - 0.5) * 3.0;
            let cross = ((x as f32 - w as f32 * 0.5) * hatch.cos()
                + (y as f32 - h as f32 * 0.5) * hatch.sin())
                / spacing
                + wob;
            let line = (cross - cross.round()).abs() * spacing;
            let dark = (0.62 - l).max(0.0) * 2.2;
            let a = (e * 0.9)
                .clamp(0.0, 1.0)
                .max(if line < lw * dark * 1.6 { 0.55 } else { 0.0 });
            if a > 0.02 {
                out.blend_coverage(x as i32, y as i32, inkc, a);
            }
        }
    }
    out
}

pub fn engraving(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let inkc = ink(st);
    let lw = st.f32("lineWidth").max(0.5) * ctx.scale();
    let spacing = (st.f32("lineSpacing") * 0.5 * ctx.scale()).max(2.0);
    let mut y = 0.0f32;
    while y < h as f32 {
        let mut x = 0.0f32;
        while x < w as f32 {
            let l = luma(src.get_clamped(x as i32, y as i32));
            let thick = l.powf(0.8) * lw * 1.7 + 0.25;
            for k in 0..=thick.ceil() as i32 {
                let yy = y as i32 + k;
                if yy < h as i32 {
                    let d = k as f32 - thick * 0.5;
                    if d.abs() <= thick * 0.5 + 0.5 {
                        out.blend_coverage(x as i32, yy, inkc, 0.9);
                    }
                }
            }
            x += 1.0;
        }
        y += spacing;
    }
    out
}

pub fn warhol(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let cols = st.i32("panelCols").clamp(1, 6);
    let rows = st.i32("panelRows").clamp(1, 6);
    let levels = st.i32("levels").max(2);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let pw = w as f32 / cols as f32;
    let ph = h as f32 / rows as f32;
    let fallback: &'static [[u8; 3]] = &[
        [255, 60, 150],
        [60, 220, 255],
        [255, 220, 40],
        [120, 80, 255],
        [80, 255, 150],
        [255, 120, 30],
    ];
    for y in 0..h {
        for x in 0..w {
            let px = (x as f32 / pw).floor() as i32;
            let py = (y as f32 / ph).floor() as i32;
            let panel = py * cols + px;
            let ox = ((x as f32) - px as f32 * pw) / pw;
            let oy = ((y as f32) - py as f32 * ph) / ph;
            let sx = ((ox * w as f32) as u32).min(w - 1);
            let sy = ((oy * h as f32) as u32).min(h - 1);
            let q = posterize_colour(src.get_u(sx, sy), levels);
            let pal = style_palette(st, fallback);
            let a = pal[(panel as usize) % pal.len()];
            let b = pal[(panel as usize + 2) % pal.len()];
            let t = luma(q).powf(0.9);
            let c = lerp_rgb([a[0], a[1], a[2], 255], [b[0], b[1], b[2], 255], t);
            out.set(x as i32, y as i32, [c[0], c[1], c[2], 255]);
        }
    }
    let _ = ctx;
    out
}

pub fn blueprint(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, [14, 64, 150, 255]);
    let grid = (st.f32("gridSize") * ctx.scale()).max(6.0);
    let edges = glyph_effects::blurs::sobel_magnitude(src);
    let lw = st.f32("strokeWidth").max(0.5) * ctx.scale();
    let mut gx = 0.0f32;
    while gx < w as f32 {
        draw_line(&mut out, gx, 0.0, gx, h as f32, 0.6, [70, 130, 210, 90]);
        gx += grid;
    }
    let mut gy = 0.0f32;
    while gy < h as f32 {
        draw_line(&mut out, 0.0, gy, w as f32, gy, 0.6, [70, 130, 210, 90]);
        gy += grid;
    }
    for y in 0..h {
        for x in 0..w {
            let e = edges[(y * w + x) as usize];
            if e > 0.28 {
                let a = ((e - 0.28) * 3.2).clamp(0.0, 1.0);
                out.blend_coverage(x as i32, y as i32, [235, 244, 255, 255], a.min(lw));
            }
        }
    }
    out
}

pub fn halftone(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let inkc = ink(st);
    let scale = (st.f32("screenScale") * ctx.scale()).max(2.0);
    let ang = st.f32("screenAngle").to_radians();
    let (ca, sa) = (ang.cos(), ang.sin());
    let half = w.max(h) as f32;
    let n = (half / scale).ceil() as i32 + 2;
    for gy in -n..n {
        for gx in -n..n {
            let ux = gx as f32 * scale;
            let uy = gy as f32 * scale;
            let cx = w as f32 * 0.5 + ux * ca - uy * sa;
            let cy = h as f32 * 0.5 + ux * sa + uy * ca;
            if cx < -scale || cy < -scale || cx > w as f32 + scale || cy > h as f32 + scale {
                continue;
            }
            let c = src.get_clamped(cx as i32, cy as i32);
            let l = luma(c);
            let r = (l.sqrt()) * scale * 0.72;
            if r > 0.3 {
                let col = paint_color(st, c, Some(inkc));
                let col = [
                    inkc[0].wrapping_add(col[0] / 4).max(inkc[0] / 2),
                    inkc[1],
                    inkc[2],
                    255,
                ];
                fill_circle(
                    &mut out,
                    cx,
                    cy,
                    r,
                    if is_mono_mode(st) { inkc } else { col },
                );
            }
        }
    }
    out
}

pub fn ukiyoe(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let fallback: &'static [[u8; 3]] = &[
        [28, 35, 58],
        [190, 54, 44],
        [232, 192, 120],
        [52, 102, 128],
        [240, 226, 196],
    ];
    let pal = style_palette(st, fallback);
    let grain = st.f32("grain") / 100.0;
    let edges = glyph_effects::blurs::sobel_magnitude(src);
    let inkc = ink(st);
    for y in 0..h {
        for x in 0..w {
            let c = src.get_u(x, y);
            let l = luma(c);
            let t = (l + (value_noise(x as f32 * 0.08, y as f32 * 0.08, 5) - 0.5) * 0.18 * grain)
                .clamp(0.0, 1.0);
            let col = sample_gradient(pal, t);
            let mut out_c = [col[0], col[1], col[2]];
            let e = edges[(y * w + x) as usize];
            if e > 0.42 {
                out_c = [inkc[0], inkc[1], inkc[2]];
            }
            if grain > 0.0 && hash2(x as i32, y as i32, 13) < 0.03 * grain {
                out_c = [
                    out_c[0].saturating_sub(20),
                    out_c[1].saturating_sub(20),
                    out_c[2].saturating_sub(20),
                ];
            }
            out.set(x as i32, y as i32, [out_c[0], out_c[1], out_c[2], 255]);
        }
    }
    let _ = ctx;
    out
}

pub fn posterize(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let levels = st.i32("levels").max(2);
    for y in 0..h {
        for x in 0..w {
            let c = posterize_colour(src.get_u(x, y), levels);
            out.set(x as i32, y as i32, paint_color(st, c, None));
        }
    }
    let _ = ctx;
    out
}

pub fn mezzotint(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, ink(st));
    let inkc = ink(st);
    let paperc = paper(st);
    let dens = st.f32("dotDensity") / 100.0;
    let scale = ctx.scale();
    for y in 0..h {
        for x in 0..w {
            let l = luma(src.get_u(x, y)).powf(0.75);
            let bn = blue_noise_at((x as f32 / scale) as i32, (y as f32 / scale) as i32);
            let g = hash2(x as i32, y as i32, 91);
            let t = (bn * 0.65 + g * 0.35).clamp(0.0, 1.0);
            let a = ((l - (1.0 - dens)) * 1.6).clamp(0.0, 1.0);
            out.set(
                x as i32,
                y as i32,
                if t < a {
                    [paperc[0], paperc[1], paperc[2], 255]
                } else {
                    [inkc[0], inkc[1], inkc[2], 255]
                },
            );
        }
    }
    out
}

pub fn pointillize(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let cell = (st.f32("dotSize") * 6.0 * ctx.scale()).max(4.0);
    let jitter = 0.35 + 0.65 * (st.f32("jitter") / 100.0);
    let seed = st.i32("seed") as u32 + 5;
    let pts = jittered_points(w as f32, h as f32, cell, jitter, seed);
    for p in pts {
        let c = src.get_clamped(p[0] as i32, p[1] as i32);
        let c = paint_color(st, c, None);
        let r = cell * (0.32 + hash2(p[0] as i32, p[1] as i32, seed) * 0.22);
        fill_circle(&mut out, p[0], p[1], r, [c[0], c[1], c[2], 255]);
    }
    out
}

pub fn crosshatch(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, paper(st));
    let inkc = ink(st);
    let layers = st.i32("hatchLayers").clamp(1, 8);
    let base = st.f32("hatchAngle").to_radians();
    let spacing = (st.f32("lineSpacing") * 0.5 * ctx.scale()).max(2.0);
    let lw = st.f32("lineWidth").max(0.5) * 0.6 * ctx.scale();
    for li in 0..layers {
        let ang = base + (li as f32) * std::f32::consts::PI / layers as f32;
        let threshold = 1.0 - (li as f32 + 0.85) / layers as f32;
        let (ca, sa) = (ang.cos(), ang.sin());
        for y in 0..h {
            for x in 0..w {
                let l = luma(src.get_u(x, y));
                if l > threshold {
                    continue;
                }
                let d =
                    ((x as f32 - w as f32 * 0.5) * ca + (y as f32 - h as f32 * 0.5) * sa) / spacing;
                let line = (d - d.round()).abs() * spacing;
                if line < lw * (1.0 + (threshold - l) * 3.0) {
                    out.blend_coverage(x as i32, y as i32, inkc, 0.92);
                }
            }
        }
    }
    out
}

pub fn halftone_cmyk(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let mut out = Bitmap::new(w, h, [255, 255, 255, 255]);
    let scale = (st.f32("screenScale") * 0.9 * ctx.scale()).max(2.0);
    let plates: [(f32, usize); 4] = [(15.0, 0), (75.0, 1), (0.0, 2), (45.0, 3)];
    let cov = |x: u32, y: u32, plate: usize| -> f32 {
        let c = src.get_u(x, y);
        let (r, g, b) = (
            c[0] as f32 / 255.0,
            c[1] as f32 / 255.0,
            c[2] as f32 / 255.0,
        );
        let k = 1.0 - r.max(g).max(b);
        match plate {
            0 => ((1.0 - r - k) / (1.0 - k + 1e-4)).clamp(0.0, 1.0),
            1 => ((1.0 - g - k) / (1.0 - k + 1e-4)).clamp(0.0, 1.0),
            2 => ((1.0 - b - k) / (1.0 - k + 1e-4)).clamp(0.0, 1.0),
            _ => k,
        }
    };
    // Sample coverage per output pixel and decide whether a screen dot at that
    // pixel's location in the rotated screen lattice is lit.
    let mut buf = vec![[1.0f32; 3]; (w * h) as usize];
    for (pi, &(ang_deg, plate)) in plates.iter().enumerate() {
        let ang = (ang_deg + 15.0 * 0.0 + st.f32("screenAngle") * 0.0).to_radians();
        let (ca, sa) = (ang.cos(), ang.sin());
        for y in 0..h {
            for x in 0..w {
                let u = (x as f32 * ca + y as f32 * sa) / scale;
                let v = (-(x as f32) * sa + y as f32 * ca) / scale;
                let du = u - u.round();
                let dv = v - v.round();
                let dist = (du * du + dv * dv).sqrt();
                // Approximate coverage from the dot's centre sample.
                let cx = (x as f32 + (u - x as f32 / scale) * scale * ca).clamp(0.0, w as f32 - 1.0)
                    as u32;
                let cy = (y as f32).clamp(0.0, h as f32 - 1.0) as u32;
                let k = cov(cx.min(w - 1), cy.min(h - 1), plate);
                let rad = k.sqrt() * 0.72;
                if dist > rad {
                    let b = &mut buf[(y * w + x) as usize];
                    let absorb: [f32; 3] = match pi {
                        0 => [1.0, 0.12, 0.08],
                        1 => [0.08, 1.0, 0.15],
                        2 => [0.1, 0.15, 1.0],
                        _ => [0.08, 0.08, 0.08],
                    };
                    for ch in 0..3 {
                        b[ch] *= absorb[ch];
                    }
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let b = buf[(y * w + x) as usize];
            out.set(
                x as i32,
                y as i32,
                [
                    (b[0] * 255.0) as u8,
                    (b[1] * 255.0) as u8,
                    (b[2] * 255.0) as u8,
                    255,
                ],
            );
        }
    }
    out
}

#[allow(dead_code)]
fn _lumalink(c: [u8; 4]) -> f32 {
    luma_u8(c[0], c[1], c[2])
}
