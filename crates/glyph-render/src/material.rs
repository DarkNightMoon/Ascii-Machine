//! Material and texture render modes: waves, oil_paint, watercolor, chrome,
//! thin_film, marble, molten, crystallize and emboss.

use crate::helpers::*;
use crate::RCtx;
use glyph_core::{luma, Bitmap, State};

pub fn waves(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let amp = st.f32("amplitude") / 100.0 * 26.0 * ctx.scale();
    let scale = (st.f32("scale") / 100.0 * 120.0 + 20.0).max(4.0) * ctx.scale();
    let shimmer = st.f32("shimmer") / 100.0;
    let t = ctx.t() * ctx.phase(st.f32("animSpeed"));
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / scale;
            let fy = y as f32 / scale;
            let ox = (fy * std::f32::consts::TAU + t * 1.5).sin() * amp
                + (fx * 3.1 + fy * 2.0 + t).sin() * amp * 0.35;
            let oy = (fx * std::f32::consts::TAU + t * 1.2).cos() * amp * 0.7
                + (fx * 2.4 - fy * 2.7 - t * 0.8).sin() * amp * 0.3;
            let sx = (x as f32 + ox).clamp(0.0, w as f32 - 0.001);
            let sy = (y as f32 + oy).clamp(0.0, h as f32 - 0.001);
            let mut c = src.sample_bilinear(sx, sy);
            c = paint_color(st, c, None);
            // Specular shimmer from the displacement gradient.
            let crest = ((ox / amp.max(0.01)) * 0.5 + 0.5).powi(6) * shimmer * 120.0;
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 + crest).min(255.0) as u8;
            }
            out.set(x, y, c);
        }
    }
    out
}

/// Kuwahara filter: paints each pixel with the least-variance quadrant mean.
pub fn oil_paint(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let scale = st.f32("scale") / 100.0;
    let brush = ((1.0
        + st.f32("relief") / 50.0
        + st.f32("texture") / 100.0
        + (st.f32("levels") - 2.0) * 0.25)
        * (0.4 + scale)
        * ctx.scale())
    .max(1.5) as i32;
    let q = (brush / 2).max(1);
    let src = glyph_effects::blurs::fast_blur(src, brush as f32 * 0.25);
    let mut mean = vec![[0.0f32; 3]; (w * h) as usize];
    let mut var = vec![0.0f32; (w * h) as usize];
    // Sliding-window sums for speed.
    let sw = q * 2 + 1;
    let mut sum = vec![[0.0f32; 3]; (w * h) as usize];
    let mut sum2 = vec![0.0f32; (w * h) as usize];
    for y in 0..h {
        let mut acc = [0.0f32; 3];
        let mut acc2 = 0.0f32;
        for x in 0..w {
            // incremental column sums are simpler: recompute box via integral not optimised for clarity
            let _ = (acc, acc2);
            let mut s = [0.0f32; 3];
            let mut s2 = 0.0f32;
            for dy in -q..=q {
                for dx in -q..=q {
                    let c = src.get_clamped(x + dx, y + dy);
                    let l = luma(c);
                    let _ = l;
                    for k in 0..3 {
                        s[k] += c[k] as f32;
                    }
                    s2 += (c[0] as f32) * (c[0] as f32)
                        + (c[1] as f32) * (c[1] as f32)
                        + (c[2] as f32) * (c[2] as f32);
                }
            }
            let n = (sw * sw) as f32;
            sum[(y * w + x) as usize] = [s[0] / n, s[1] / n, s[2] / n];
            sum2[(y * w + x) as usize] = s2 / n;
            acc = s;
            acc2 = s2;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut best_v = f32::MAX;
            let mut best_c = [0.0f32; 3];
            for &(ox, oy) in &[(-q, -q), (q, -q), (-q, q), (q, q)] {
                let px = (x + ox).clamp(0, w - 1) as usize;
                let py = (y + oy).clamp(0, h - 1) as usize;
                let i = py * w as usize + px;
                let m = sum[i];
                let v = (sum2[i] - (m[0] * m[0] + m[1] * m[1] + m[2] * m[2])).max(0.0);
                if v < best_v {
                    best_v = v;
                    best_c = m;
                }
            }
            mean[(y * w + x) as usize] = best_c;
            var[(y * w + x) as usize] = best_v;
        }
    }
    for i in 0..mean.len() {
        let x = (i as u32 % w as u32) as i32;
        let y = (i as u32 / w as u32) as i32;
        let c = paint_color(
            st,
            [mean[i][0] as u8, mean[i][1] as u8, mean[i][2] as u8, 255],
            None,
        );
        // Brush relief: brighten low-variance flat strokes.
        let relief = (var[i].sqrt() * 0.004).clamp(0.0, 0.12);
        out.set(
            x,
            y,
            [
                (c[0] as f32 * (1.0 - relief) + 12.0 * relief) as u8,
                (c[1] as f32 * (1.0 - relief) + 12.0 * relief) as u8,
                (c[2] as f32 * (1.0 - relief) + 12.0 * relief) as u8,
                255,
            ],
        );
    }
    out
}

pub fn watercolor(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [250, 246, 236, 255]);
    let spread = (st.f32("scale") + st.f32("relief") * 0.5) / 100.0;
    let wet = st.f32("texture") / 100.0;
    let pigment = st.f32("relief") / 100.0;
    let seed = 33u32;
    let pass = glyph_effects::blurs::fast_blur(src, 1.5 + wet * 5.0);
    let edges = glyph_effects::blurs::sobel_magnitude(&pass);
    let paper = || -> f32 { 1.0 };
    let _ = paper;
    let mut wash = Bitmap::new(w, h, [0, 0, 0, 0]);
    for y in 0..h {
        for x in 0..w {
            // Domain warp for organic edges.
            let wx = (fbm(x as f32 * 0.012, y as f32 * 0.012, seed, 3) - 0.5) * 22.0 * spread;
            let wy = (fbm(x as f32 * 0.012 + 5.0, y as f32 * 0.012 + 3.0, seed, 3) - 0.5)
                * 22.0
                * spread;
            let sx = ((x as f32 + wx).clamp(0.0, w as f32 - 1.0)) as u32;
            let sy = ((y as f32 + wy).clamp(0.0, h as f32 - 1.0)) as u32;
            let c = pass.get_u(sx, sy);
            let levels = st.f32("levels").max(2.0);
            let l = luma(c);
            let q = (l * levels).floor() / levels + 0.5 / levels;
            let base = [c[0] as f32, c[1] as f32, c[2] as f32];
            let col = [
                base[0] * 0.75 + q * 255.0 * 0.25,
                base[1] * 0.75 + q * 255.0 * 0.25,
                base[2] * 0.75 + q * 255.0 * 0.25,
            ];
            // Pigment pools at the edges of washes (edge darkening).
            let e = edges[(sy * w as u32 + sx) as usize];
            let pool = (e * 1.4 * (0.4 + pigment)).clamp(0.0, 0.55);
            let col = [
                (col[0] * (1.0 - pool) + col[0] * 0.45 * pool) as u8,
                (col[1] * (1.0 - pool) + col[1] * 0.45 * pool) as u8,
                (col[2] * (1.0 - pool) + col[2] * 0.45 * pool) as u8,
                255,
            ];
            wash.set(x, y, col);
        }
    }
    // Composite the transparent wash over paper, with paper tooth showing through.
    for y in 0..h {
        for x in 0..w {
            let c = wash.get_u(x, y);
            let grain = (fbm(x as f32 * 0.25, y as f32 * 0.25, seed ^ 7, 2) - 0.5)
                * (0.4 + st.f32("grain") / 100.0);
            let alpha = (0.78 + 0.2 * wet + grain * 0.14 * pigment).clamp(0.0, 1.0);
            let paper_c = [
                250.0 + grain * 18.0,
                246.0 + grain * 18.0,
                236.0 + grain * 16.0,
            ];
            let out_c = [
                (c[0] as f32 * (1.0 - alpha) + paper_c[0] * alpha).clamp(0.0, 255.0) as u8,
                (c[1] as f32 * (1.0 - alpha) + paper_c[1] * alpha).clamp(0.0, 255.0) as u8,
                (c[2] as f32 * (1.0 - alpha) + paper_c[2] * alpha).clamp(0.0, 255.0) as u8,
                255,
            ];
            out.set(x, y, out_c);
        }
    }
    out
}

pub fn chrome(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let polish = 1.0 - st.f32("roughness") / 100.0;
    let refl = st.f32("metallic") / 100.0;
    let inten = st.f32("intensity") / 100.0;
    let relief = st.f32("relief") / 100.0;
    let blur = glyph_effects::blurs::fast_blur(src, 1.0 + (1.0 - polish) * 6.0);
    let env = |u: f32, v: f32| -> [f32; 3] {
        // Studio environment: sky above, hot horizon band, dark floor.
        let sky = (0.55 + 0.45 * (v * 2.0).sin()).clamp(0.0, 1.0);
        let band = ((v - 0.15).abs() * 9.0).max(0.0);
        let band = (-band * band).exp();
        let base = 0.18 + 0.72 * sky;
        let ground = if v > 0.35 {
            0.3 + 0.25 * (u * 9.0).sin()
        } else {
            base
        };
        let k = ground * (1.0 - 0.25 * refl) + band * 0.8;
        [k * 0.92, k * 0.97, k * 1.05]
    };
    for y in 0..h {
        for x in 0..w {
            let l = luma(blur.get_clamped(x, y));
            let gx = luma(blur.get_clamped(x + 2, y)) - luma(blur.get_clamped(x - 2, y));
            let gy = luma(blur.get_clamped(x, y + 2)) - luma(blur.get_clamped(x, y - 2));
            let nx = -gx * (2.0 + relief * 8.0 + polish * 4.0);
            let ny = -gy * (2.0 + relief * 8.0 + polish * 4.0);
            let nz = 1.0f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            let (nx, ny, nz) = (nx * inv, ny * inv, nz * inv);
            let vx = (x as f32 / w as f32 - 0.5) * 0.3;
            let vy = (y as f32 / h as f32 - 0.5) * 0.3;
            let rv = 2.0 * (nx * vx + ny * vy + nz) / 1.0;
            let rx = rv * nx - vx;
            let ry = rv * ny - vy;
            let u = rx * 0.5 + 0.5;
            let v = ry * 0.5 + 0.5;
            let e = env(u, v);
            let c = paint_color(st, [0, 0, 0, 255], None);
            let _ = c;
            let lum = (0.35 + 0.65 * l) * (0.5 + inten * 0.6);
            let col = [
                (e[0] * lum * 255.0) as u8,
                (e[1] * lum * 255.0) as u8,
                (e[2] * lum * 255.0) as u8,
                255,
            ];
            let col = paint_color(st, col, None);
            out.set(x, y, col);
        }
    }
    out
}

pub fn thin_film(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let thickness = st.f32("thickness") / 100.0;
    let opacity = st.f32("intensity") / 100.0;
    let sheen = st.f32("shimmer") / 100.0;
    let sc = (st.f32("scale") / 50.0).max(0.05);
    let seed = 19u32;
    for y in 0..h {
        for x in 0..w {
            let l = luma(src.get_u(x, y));
            let n = fbm(x as f32 * 0.006 * sc, y as f32 * 0.006 * sc, seed, 3);
            let film = thickness * (0.6 + 0.5 * l) + n * 0.35;
            // Interference colour: wavelength shifts with film thickness.
            let hue = (film * 720.0 + (1.0 - l) * 140.0) % 360.0;
            let iri = glyph_core::hsv_to_rgb(hue, 0.75, 1.0);
            let base = src.get_u(x, y);
            let diag = (((x + y) as f32 / (w + h) as f32) * 6.0).sin() * 0.5 + 0.5;
            let sheen_k = diag.powf(5.0) * sheen;
            let k = opacity * (0.35 + 0.65 * l);
            let mut col = [0f32; 3];
            for c in 0..3 {
                col[c] =
                    base[c] as f32 * (1.0 - k * 0.6) + iri[c] as f32 * k + 255.0 * sheen_k * 0.35;
            }
            out.set(
                x,
                y,
                [
                    col[0].clamp(0.0, 255.0) as u8,
                    col[1].clamp(0.0, 255.0) as u8,
                    col[2].clamp(0.0, 255.0) as u8,
                    255,
                ],
            );
        }
    }
    let _ = ctx;
    out
}

pub fn marble(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let sc = st.f32("scale") / 100.0;
    let vein = (st.f32("veinAmount") / 100.0 * 3.0 + 0.5) * (0.5 + sc * 2.0);
    let contrast =
        (st.f32("texture") / 100.0 * 0.6 + st.f32("intensity") / 100.0 * 0.6).clamp(0.05, 1.5);
    let seed = 27u32;
    let a = st.color("targetColorA");
    let b = st.color("targetColorB");
    let use_pal = !style_palette(st, &[]).is_empty();
    let pal = style_palette(st, &[]);
    for y in 0..h {
        for x in 0..w {
            let l = luma(src.get_u(x, y));
            let fx =
                x as f32 * 0.008 * vein + (ctx.time as f32 * 0.02 * (st.f32("animSpeed") / 100.0));
            let fy = y as f32 * 0.008 * vein;
            let turb = fbm(fx * 2.0, fy * 2.0, seed, 5) * 2.2 + l * 0.9;
            let m = (fx * 3.0 + fy * 1.5 + turb).sin() * 0.5 + 0.5;
            let v = (1.0 - (m * 1.0).abs().powf(2.6 * (0.5 + contrast))).clamp(0.0, 1.0);
            let t = (v * (0.55 + 0.45 * contrast) + l * 0.25).clamp(0.0, 1.0);
            let c = if use_pal {
                let s = sample_gradient(pal, t);
                [s[0], s[1], s[2], 255]
            } else {
                lerp_rgb(a, b, t)
            };
            out.set(x, y, c);
        }
    }
    out
}

pub fn molten(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let heat = (st.f32("intensity") / 100.0).max(0.05);
    let flow = (st.f32("scale") / 100.0 * 1.5).max(0.05);
    let glow = st.f32("glowStrength") / 100.0;
    let texture = 0.5 + st.f32("texture") / 100.0;
    let thr = (st.f32("threshold") / 100.0 * 0.6).min(0.6);
    let t = ctx.t() * ctx.phase(st.f32("animSpeed"));
    let blur = glyph_effects::blurs::fast_blur(src, 2.0);
    let ramp: [[u8; 3]; 7] = [
        [3, 0, 6],
        [40, 2, 20],
        [120, 12, 10],
        [220, 50, 8],
        [255, 120, 12],
        [255, 200, 50],
        [255, 246, 190],
    ];
    for y in 0..h {
        for x in 0..w {
            let wx = (fbm(x as f32 * 0.012, y as f32 * 0.012 + t * 0.3, 3, 4) - 0.5) * 60.0 * flow;
            let wy = (fbm(x as f32 * 0.012 + 4.0, y as f32 * 0.012 - t * 0.25, 7, 4) - 0.5)
                * 60.0
                * flow;
            let sx = (x as f32 + wx).clamp(0.0, w as f32 - 1.0) as u32;
            let sy = (y as f32 + wy).clamp(0.0, h as f32 - 1.0) as u32;
            let l = luma(blur.get_u(sx, sy));
            let v = (l * (0.7 + heat * 0.9)
                + (fbm(x as f32 * 0.02, y as f32 * 0.02 + t * 0.5, 9, 3) - 0.5)
                    * 0.25
                    * heat
                    * texture)
                .clamp(0.0, 1.0);
            let v = ((v - thr) / (1.0 - thr))
                .clamp(0.0, 1.0)
                .powf(1.0 - glow * 0.4);
            let col = sample_gradient(&ramp, v);
            out.set(x, y, [col[0], col[1], col[2], 255]);
        }
    }
    out
}

pub fn crystallize(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let cell = (st.f32("facetSize") * ctx.scale()).max(4.0);
    let edge = ((st.f32("bevel") / 100.0 * 6.0) + 0.3).max(0.3) * ctx.scale();
    let glow = st.f32("relief") / 100.0;
    let sparkle = st.f32("sparkle") / 100.0;
    let seed = 37u32;
    let vor = Voronoi::new(w as f32, h as f32, cell, 0.85, seed);
    let mut cols: Vec<[u8; 4]> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (idx, d1, d2, v) = vor.query(x as f32 + 0.5, y as f32 + 0.5);
            if cols.len() <= idx {
                cols.resize(idx + 1, [0, 0, 0, 255]);
            }
            if cols[idx][3] == 0 {
                let site = [x as f32 + v[0], y as f32 + v[1]];
                let s = src.get_clamped(site[0] as i32, site[1] as i32);
                let l = luma(s);
                // Facet normal tiles the surface; each facet catches light differently.
                let n = hash2(idx as i32, 5, seed);
                let shade = 0.55 + 0.9 * n;
                let sat = 1.3;
                let c = [
                    (l + (s[0] as f32 / 255.0 - l) * sat).clamp(0.0, 1.0) * 255.0 * shade,
                    (l + (s[1] as f32 / 255.0 - l) * sat).clamp(0.0, 1.0) * 255.0 * shade,
                    (l + (s[2] as f32 / 255.0 - l) * sat).clamp(0.0, 1.0) * 255.0 * shade,
                ];
                cols[idx] = [
                    c[0].clamp(0.0, 255.0) as u8,
                    c[1].clamp(0.0, 255.0) as u8,
                    c[2].clamp(0.0, 255.0) as u8,
                    255,
                ];
            }
            let mut c = cols[idx];
            // Bright facet edges with optional glow.
            let g = (1.0 - d2 / edge.max(0.5)).clamp(0.0, 1.0);
            let g = g.powf(1.0 + (1.0 - glow) * 4.0) * (0.7 + 0.5 * glow);
            for v in c.iter_mut().take(3) {
                *v = (*v as f32 + 255.0 * g * 0.8).min(255.0) as u8;
            }
            // Sparkle at facet rims.
            let sparkle_cut = 0.82 + (1.0 - sparkle) * 0.35;
            if d2 < 1.2 && hash2(idx as i32, 21, seed) > sparkle_cut {
                c = [255, 255, 255, 255];
            }
            let c = paint_color(st, c, None);
            out.set(x, y, c);
            let _ = d1;
        }
    }
    out
}

pub fn emboss(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let depth = (st.f32("scale") / 100.0 * 2.0 + st.f32("relief") / 100.0) * 2.0 + 1.0;
    let light = (st.f32("intensity") * 0.9).to_radians();
    let contrast = st.f32("relief") / 100.0;
    let metallic = st.f32("metallic") / 100.0;
    let levels = st.f32("levels").max(2.0);
    let blur = glyph_effects::blurs::fast_blur(src, 1.0);
    let (lx, ly) = (-light.cos(), -light.sin());
    let step = depth.max(1.0);
    for y in 0..h {
        for x in 0..w {
            let hx = luma(blur.get_clamped((x as f32 + step) as i32, y))
                - luma(blur.get_clamped((x as f32 - step) as i32, y));
            let hy = luma(blur.get_clamped(x, (y as f32 + step) as i32))
                - luma(blur.get_clamped(x, (y as f32 - step) as i32));
            let shade = -(hx * lx + hy * ly) * (1.2 + contrast * 1.5);
            let base = luma(src.get_u(x, y));
            let v = (0.5 + shade * 0.9 + (base - 0.5) * 0.22).clamp(0.0, 1.0);
            let v = (v * levels).floor() / levels + 0.5 / levels;
            let g = (v * 255.0) as u8;
            let b = (g as f32 * (0.97 + 0.06 * metallic)).min(255.0) as u8;
            out.set(x, y, [g, g, b, 255]);
        }
    }
    let _ = ctx;
    out
}
