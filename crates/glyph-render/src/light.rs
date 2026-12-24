//! Light and colour render modes: disco, anaglyph, gradient_map, prism,
//! dreamdust, light_wind, starburst, warpbloom, duotone, edge_glow and lens.

use crate::helpers::*;
use crate::RCtx;
use glyph_core::{hsv_to_rgb, luma, rgb_to_hsv, Bitmap, State};

pub fn disco(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    let beams = st.i32("beams").clamp(1, 12);
    let inten = st.f32("intensity") / 100.0;
    let sweep = st.f32("sweep").to_radians() + ctx.t() * ctx.phase(st.f32("animSpeed")) * 1.7;
    let hue0 = st.f32("hue");
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.15;
    let mut light = vec![[0f32; 3]; (w * h) as usize];
    for b in 0..beams {
        let a = sweep + (b as f32 / beams as f32) * std::f32::consts::TAU;
        let (dx, dy) = (a.cos(), a.sin().abs().max(0.25));
        let c = hsv_to_rgb((hue0 + b as f32 * 360.0 / beams as f32) % 360.0, 0.85, 1.0);
        let reach = (h as f32) * 1.1;
        for s in (0..reach as i32).step_by(2) {
            let t = s as f32 / reach;
            let px = cx + dx * t * reach;
            let py = cy + dy * t * reach;
            let rad = (0.035 + 0.09 * t) * w.min(h) as f32;
            let x0 = (px - rad).max(0.0) as i32;
            let x1 = (px + rad).min(w as f32 - 1.0) as i32;
            let y0 = (py - rad).max(0.0) as i32;
            let y1 = (py + rad).min(h as f32 - 1.0) as i32;
            let fall = (1.0 - t * 0.65) * inten;
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    let d2 =
                        ((xx as f32 - px).powi(2) + (yy as f32 - py).powi(2)) / (rad * rad + 0.01);
                    let g = (1.0 - d2).clamp(0.0, 1.0) * fall;
                    let cell = &mut light[(yy * w + xx) as usize];
                    cell[0] += c[0] as f32 * g;
                    cell[1] += c[1] as f32 * g;
                    cell[2] += c[2] as f32 * g;
                }
            }
        }
    }
    let sparkle = st.f32("sparkle") / 100.0;
    for y in 0..h {
        for x in 0..w {
            let c = src.get_u(x as u32, y as u32);
            let l = light[(y * w + x) as usize];
            let mut col = [0f32; 3];
            for k in 0..3 {
                col[k] = c[k] as f32 * (0.55 + 0.45 * (0.3 + l[2] / 255.0).min(1.0)) + l[k] * 1.4;
            }
            if sparkle > 0.0 && hash2(x, y, 37) < 0.0025 * sparkle {
                col = [255.0, 250.0, 230.0];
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
    out
}

pub fn anaglyph(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let dx = (st.f32("rgbShift") * 1.6 * ctx.scale()).round() as i32
        + ((st.f32("angle") * 0.05).round() as i32);
    for y in 0..h {
        for x in 0..w {
            let r = src.get_clamped(x + dx, y);
            let b = src.get_clamped(x - dx, y);
            let rl = luma(r);
            let bl = luma(b);
            out.set(
                x,
                y,
                [
                    (rl * 255.0) as u8,
                    ((rl + bl) * 90.0) as u8,
                    (bl * 255.0) as u8,
                    255,
                ],
            );
        }
    }
    out
}

pub fn gradient_map(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    // Use the active style palette if one is named, else the two target colours.
    let a = st.color("targetColorA");
    let b = st.color("targetColorB");
    let pal = style_palette(st, &[]);
    for y in 0..h {
        for x in 0..w {
            let l = luma(src.get_u(x, y));
            let t = l.powf(st.f32("gamma").max(0.1));
            let c = if pal.is_empty() {
                lerp_rgb(a, b, t)
            } else {
                let s = sample_gradient(pal, t);
                [s[0], s[1], s[2], 255]
            };
            // Keep the gradient mapping monochrome-safe under colorMode mono.
            let c = if is_mono_mode(st) {
                [c[0], c[1], c[2], 255]
            } else {
                c
            };
            out.set(x, y, c);
        }
    }
    out
}

pub fn prism(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let disp = st.f32("dispersion") / 100.0;
    let ang = st.f32("angle").to_radians();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let (ca, sa) = (ang.cos(), ang.sin());
    let max_off = disp * 18.0 * ctx.scale();
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 - cx) / cx;
            let ny = (y as f32 - cy) / cy;
            let d = (nx * ca + ny * sa) * max_off;
            let r = src.get_clamped((x as f32 + d) as i32, y);
            let g = src.get_u(x, y);
            let b = src.get_clamped((x as f32 - d) as i32, y);
            out.set(x, y, [r[0], g[1], b[2], 255]);
        }
    }
    out
}

pub fn dreamdust(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    let sparkle = st.f32("sparkle") / 100.0;
    let hue = st.f32("hue");
    let speed = ctx.phase(st.f32("animSpeed"));
    let count = (w as f32 * h as f32 / 3000.0 * (0.5 + sparkle * 2.0)) as i32;
    for i in 0..count {
        let seed = (i as u32).wrapping_mul(2654435761);
        let bx = hash_u32(seed) as f32 / u32::MAX as f32 * w as f32;
        let by = hash_u32(seed ^ 0x9e37) as f32 / u32::MAX as f32 * h as f32;
        let rise = ((ctx.t() * speed * (0.3 + hash_u32(seed ^ 3) as f32 / u32::MAX as f32 * 0.8))
            % 1.0)
            * 40.0;
        let x = bx + (ctx.t() * speed * 0.2 + i as f32).sin() * 6.0;
        let y = (by - rise).rem_euclid(h as f32);
        let tw = (((ctx.t() * speed * 3.0 + i as f32 * 1.7).sin()) * 0.5 + 0.5).powi(3);
        let r = (1.0 + 2.5 * tw) * ctx.scale();
        let c = hsv_to_rgb(
            (hue + hash_u32(seed ^ 5) as f32 / u32::MAX as f32 * 80.0) % 360.0,
            0.35 + 0.3 * tw,
            1.0,
        );
        let col = [
            ((c[0] as f32 + 255.0) * 0.5) as u8,
            ((c[1] as f32 + 255.0) * 0.5) as u8,
            ((c[2] as f32 + 255.0) * 0.5) as u8,
            (120.0 + 135.0 * tw) as u8,
        ];
        fill_circle(&mut out, x, y, r * 2.2, [col[0], col[1], col[2], 50]);
        fill_circle(&mut out, x, y, r, col);
    }
    out
}

pub fn light_wind(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    let speed = ctx.phase(st.f32("animSpeed")) * (0.4 + st.f32("windSpeed") / 100.0);
    let ang = (st.f32("windAngle") + (ctx.t() * speed * 12.0)).to_radians();
    let inten = st.f32("intensity") / 100.0;
    let count = 140;
    let len = (0.12 + st.f32("glow") / 100.0 * 0.3) * w.max(h) as f32;
    let (dx, dy) = (ang.cos(), ang.sin());
    for i in 0..count {
        let seed = (i as u32).wrapping_mul(747796405).wrapping_add(2891336453);
        let hx = hash_u32(seed) as f32 / u32::MAX as f32;
        let hy = hash_u32(seed ^ 0x5bd1) as f32 / u32::MAX as f32;
        let sp = 0.4 + hash_u32(seed ^ 0x77) as f32 / u32::MAX as f32 * 0.9;
        let travel = (ctx.t() * speed * sp * 0.35) % 1.0 * 1.4 - 0.2;
        let x = (hx + dx * travel) * w as f32;
        let y = (hy + dy * travel) * h as f32;
        let col = paint_color(st, src.get_clamped(x as i32, y as i32), None);
        let l = luma(col);
        let c = [
            ((col[0] as f32 * 1.3 + 60.0).min(255.0)) as u8,
            ((col[1] as f32 * 1.3 + 60.0).min(255.0)) as u8,
            ((col[2] as f32 * 1.3 + 60.0).min(255.0)) as u8,
            ((60.0 + 140.0 * l) * inten) as u8,
        ];
        draw_line(
            &mut out,
            x,
            y,
            x + dx * len * 0.6,
            y + dy * len * 0.6,
            1.4 * ctx.scale(),
            c,
        );
    }
    out
}

pub fn starburst(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let sym = st.i32("symmetry").clamp(2, 16);
    let rot = (st.f32("rotation") + ctx.t() * ctx.phase(st.f32("animSpeed")) * 20.0).to_radians();
    let zoom = 1.0 + st.f32("zoom") / 100.0 * 0.0;
    let cx = st.f32("centerX") / 100.0;
    let cy = st.f32("centerY") / 100.0;
    let sector = std::f32::consts::TAU / sym as f32;
    let period = if sym % 2 == 0 { sector } else { sector * 2.0 };
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 + 0.5) / w as f32 - cx;
            let ny = (y as f32 + 0.5) / h as f32 - cy;
            let r = (nx * nx + ny * ny).sqrt() / zoom;
            let mut a = (ny.atan2(nx) + rot).rem_euclid(period);
            if a > period * 0.5 {
                a = period - a;
            }
            let sx = (cx + r * a.cos()) * w as f32;
            let sy = (cy + r * a.sin()) * h as f32;
            let c = src.get_clamped(sx as i32, sy as i32);
            let l = luma(c);
            let c = paint_color(st, c, None);
            let k = 0.9 + 0.1 * (l - 0.5);
            out.set(
                x,
                y,
                [
                    (c[0] as f32 * k).clamp(0.0, 255.0) as u8,
                    (c[1] as f32 * k).clamp(0.0, 255.0) as u8,
                    (c[2] as f32 * k).clamp(0.0, 255.0) as u8,
                    255,
                ],
            );
        }
    }
    out
}

pub fn warpbloom(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let inten = st.f32("intensity") / 100.0;
    let rad = st.f32("glowRadius") * ctx.scale() * 1.6;
    let thr = 0.45 + (1.0 - st.f32("threshold") / 100.0) * 0.3;
    let mut bright = Bitmap::new(w, h, [0, 0, 0, 0]);
    for y in 0..h {
        for x in 0..w {
            let c = src.get_u(x, y);
            let l = luma(c);
            let k = ((l - thr) / (1.0 - thr + 1e-3)).clamp(0.0, 1.0);
            bright.set(
                x,
                y,
                [
                    (c[0] as f32 * k) as u8,
                    (c[1] as f32 * k) as u8,
                    (c[2] as f32 * k) as u8,
                    255,
                ],
            );
        }
    }
    let glow = glyph_effects::blurs::gaussian_blur(&bright, rad.max(1.0));
    let tint = st.color("tintColor");
    let tint_amt = st.f32("tintAmount") / 100.0;
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    for y in 0..h {
        for x in 0..w {
            let c = src.get_u(x, y);
            let g = glow.get_u(x, y);
            let mut col = [0f32; 3];
            for k in 0..3 {
                let gv = g[k] as f32 * (1.0 - tint_amt) + luma(g) * tint[k] as f32 * tint_amt;
                col[k] = (c[k] as f32 + gv * inten * 1.2).min(255.0);
            }
            out.set(x, y, [col[0] as u8, col[1] as u8, col[2] as u8, 255]);
        }
    }
    out
}

pub fn duotone(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let a = st.color("targetColorA");
    let b = st.color("targetColorB");
    let levels = st.i32("levels").clamp(2, 32) as f32;
    for y in 0..h {
        for x in 0..w {
            let l = luma(src.get_u(x, y));
            let t = (l * (levels - 1.0)).round() / (levels - 1.0);
            let c = lerp_rgb(a, b, t.powf(st.f32("gamma").max(0.1)));
            out.set(x, y, c);
        }
    }
    out
}

pub fn edge_glow(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let edges = glyph_effects::blurs::sobel_magnitude(src);
    let mut eimg = Bitmap::new(w, h, [0, 0, 0, 255]);
    let mut hue = st.f32("hue");
    for y in 0..h {
        for x in 0..w {
            let e = (edges[(y * w + x) as usize] * (0.6 + st.f32("intensity") / 100.0 * 1.2))
                .clamp(0.0, 1.0);
            let l = luma(src.get_u(x, y));
            let hh = (hue + l * 90.0) % 360.0;
            let c = hsv_to_rgb(hh, 0.85, 1.0);
            eimg.set(
                x,
                y,
                [
                    (c[0] as f32 * e) as u8,
                    (c[1] as f32 * e) as u8,
                    (c[2] as f32 * e) as u8,
                    255,
                ],
            );
        }
    }
    let rad = st.f32("glowRadius").max(1.0) * ctx.scale();
    let glow = glyph_effects::blurs::gaussian_blur(&eimg, rad);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let vig = st.f32("vignette") / 100.0;
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let md = (cx * cx + cy * cy).sqrt();
    for y in 0..h {
        for x in 0..w {
            let base = src.get_u(x, y);
            let dim = 0.18
                + (1.0 - vig * (hsv_dist(x as f32, y as f32, cx, cy) / md).powi(2)).clamp(0.0, 1.0)
                    * 0.12;
            let e = eimg.get_u(x, y);
            let g = glow.get_u(x, y);
            let mut col = [0f32; 3];
            for k in 0..3 {
                col[k] = base[k] as f32 * dim
                    + e[k] as f32 * 0.9
                    + g[k] as f32 * 1.2 * (st.f32("intensity") / 100.0 + 0.3);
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
    let _ = hue;
    let _ = &mut hue;
    out
}

#[inline]
fn hsv_dist(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
    ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
}

pub fn lens(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let disp = st.f32("dispersion") / 100.0;
    let glow = st.f32("glowRadius") / 100.0;
    let vig = st.f32("vignette") / 100.0;
    let spec = st.f32("specular") / 100.0;
    let cx = st.f32("centerX") / 100.0;
    let cy = st.f32("centerY") / 100.0;
    let maxd = w.max(h) as f32 * 0.5;
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 + 0.5) / w as f32 - cx;
            let ny = (y as f32 + 0.5) / h as f32 - cy;
            let r = (nx * nx + ny * ny).sqrt() * 2.0;
            let k = disp * 0.035 * r * r;
            let sx = (x as f32 + nx * k * maxd) as i32;
            let sy = (y as f32 + ny * k * maxd) as i32;
            let c = src.get_clamped(sx, sy);
            let c2 = src.get_clamped(sx + (nx * k * maxd * 0.4) as i32, sy);
            let c3 = src.get_clamped(sx - (nx * k * maxd * 0.4) as i32, sy);
            let mut col = [c[0] as f32, c[1] as f32, c[2] as f32];
            // Slight softening + chromatic fringe.
            col[0] = col[0] * 0.9 + c2[0] as f32 * 0.1;
            col[2] = col[2] * 0.9 + c3[2] as f32 * 0.1;
            let shade = 1.0 - vig * (r * 0.75).powi(2).clamp(0.0, 1.0);
            // Rim highlight ring and a soft flare dot.
            let ring = ((r - 0.72).abs() / 0.03).clamp(0.0, 1.0);
            let flare = (1.0 - ((r - 0.35) * 3.0).abs()).clamp(0.0, 1.0).powi(2);
            for (ch, entry) in col.iter_mut().enumerate() {
                *entry = *entry * shade
                    + 255.0
                        * (ring * spec * 0.35
                            + flare * spec * (0.5 - 0.1 * ch as f32) * (0.6 + glow));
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
            let _ = &rgb_to_hsv;
        }
    }
    out
}
