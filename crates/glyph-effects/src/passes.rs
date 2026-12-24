//! Implementations of the 26 frame passes (the two per-glyph effects live in
//! `charfx`).

use crate::blurs::{fast_blur, unsharp};
use crate::warps;
use crate::{EffectSpec, FxContext, PostFx};
use glyph_core::color::{clamp_u8, luma, smoothstep};
use glyph_core::font::GlyphAtlas;
use glyph_core::ramps::RAMP_STANDARD;
use glyph_core::Bitmap;

#[inline]
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let h = hash_u32(
        (x as u32)
            .wrapping_mul(374_761_393)
            .wrapping_add((y as u32).wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(2_246_822_519)),
    );
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

#[inline]
fn seed_of(post: &PostFx, key: &str, param: &str, frame: u64) -> u32 {
    let s = post.f32(key, param) as i64 as u32;
    hash_u32(s ^ (frame as u32).wrapping_mul(0x9e37_79b9))
}

pub fn apply_one(img: &mut Bitmap, post: &PostFx, spec: &EffectSpec, ctx: &FxContext) {
    let k = spec.key;
    let f = |name: &str| post.f32(k, name);
    let b = |name: &str| post.bool(k, name);
    let s = |name: &str| post.str(k, name);
    match k {
        "advBlur" => *img = fast_blur(img, ctx.px(f("radius"))),
        "vignette" => vignette(img, f("intensity") / 100.0, f("softness") / 100.0),
        "scanLines" => scan_lines(img, f("density"), f("intensity") / 100.0, ctx),
        "bloom" => bloom(
            img,
            f("threshold") / 100.0,
            ctx.px(f("radius")),
            f("intensity") / 100.0,
        ),
        "chromatic" => chromatic(img, ctx.px(f("offset")), f("angle")),
        "rgbSplit" => rgb_split(img, ctx.px(f("offset")), f("angle"), b("radial")),
        "crtCurve" => crt_curve(img, f("amount") / 100.0),
        "glitch" => glitch(
            img,
            f("intensity") / 100.0,
            ctx.px(f("size")).max(2.0),
            seed_of(post, k, "seed", ctx.frame),
            ctx,
        ),
        "filmGrain" => film_grain(img, f("intensity") / 100.0, ctx.frame),
        "pixelate" => pixelate(img, ctx.px(f("pixelSize")), f("roundness") / 100.0),
        "halftone" => halftone(img, ctx.px(f("size")), f("angle"), &s("shape")),
        "pinch" => {
            let r = f("radius") / 100.0 * img.width.max(img.height) as f32 * 0.5;
            *img = warps::warp_pinch(
                img,
                img.width as f32 * 0.5,
                img.height as f32 * 0.5,
                r,
                f("amount") / 100.0,
                warps::EdgeMode::Clamp,
            );
        }
        "spherize" => {
            let r = f("radius") / 100.0 * img.width.max(img.height) as f32 * 0.5;
            *img = warps::warp_spherize(
                img,
                img.width as f32 * 0.5,
                img.height as f32 * 0.5,
                r,
                f("amount") / 100.0,
                warps::EdgeMode::Clamp,
            );
        }
        "twirl" => {
            let r = f("radius") / 100.0 * img.width.max(img.height) as f32 * 0.5;
            *img = warps::warp_twirl(
                img,
                img.width as f32 * 0.5,
                img.height as f32 * 0.5,
                r,
                f("angle"),
                warps::EdgeMode::Clamp,
            );
        }
        "ripple" => {
            // Labelled ZigZag: sawtooth displacement along the horizontal axis.
            let amount = f("amount") / 100.0 * ctx.px(28.0);
            let wl = ctx.px(f("wavelength"));
            *img = warps::warp_zigzag(img, amount, wl, true, false, (ctx.frame as f32) * 0.05);
        }
        "zigzag" => {
            // Labelled Ripple: concentric rings.
            let r = f("radius") / 100.0 * img.width.max(img.height) as f32 * 0.5;
            let wave = ctx.px(f("wave")).max(4.0);
            let eff_ridges = (0.5 * f("ridges") + 0.5 * r / wave).clamp(1.0, 120.0);
            let amount = f("amount") / 100.0 * ctx.px(30.0);
            *img = warps::warp_ripple(
                img,
                img.width as f32 * 0.5,
                img.height as f32 * 0.5,
                r,
                eff_ridges,
                amount,
                (ctx.frame as f32) * 0.04,
            );
        }
        "polar" => {
            let deg = match s("mode").as_str() {
                "fromPolar" => 0.0,
                _ => 0.0,
            };
            *img = warps::warp_polar(img, f("amount") / 100.0, deg, true);
        }
        "shear" => {
            let lm = img.height.max(img.width) as f32;
            let p = post.f32(k, "amount");
            let _ = p;
            let amount = lm * 0.12;
            let sl = post.f32(k, "amount") / 100.0 * 0.5;
            // Use a shear angle derived from amount: 30% → ~30 degrees of skew.
            let _ = sl;
            *img = warps::warp_shear(
                img,
                amount,
                lm * 0.15,
                post.f32(k, "amount").clamp(-100.0, 100.0) * 0.45,
                (ctx.frame as f32) * 0.05,
            );
        }
        "reduceNoise" => reduce_noise(img, f("strength") / 100.0),
        "diffuse" => diffuse(img, ctx.px(f("amount") / 100.0 * 14.0), ctx.frame),
        "threshold" => threshold(img, f("level") / 100.0, f("softness") / 100.0),
        "fragment" => fragment(
            img,
            ctx.px(f("size")).max(2.0),
            f("amount") / 100.0,
            ctx.frame,
        ),
        "ascii" => ascii_overlay(
            img,
            f("level") / 100.0,
            ctx.px(f("size")).max(4.0),
            f("angle"),
            f("contrast") / 100.0,
            &s("mode"),
            ctx,
        ),
        "filmDust" => film_dust(
            img,
            f("amount") / 100.0,
            ctx.px(f("size")).max(1.0),
            ctx.frame,
        ),
        "sharpen" => {
            *img = unsharp(
                img,
                f("amount") / 100.0 * 1.6 * ((f("size") / 2.0).max(0.4)),
            )
        }
        "noise" => noise(
            img,
            f("amount") / 100.0,
            ctx.px(f("size")).max(1.0),
            b("colour"),
            ctx.frame,
        ),
        _ => {}
    }
}

pub fn vignette(img: &mut Bitmap, intensity: f32, softness: f32) {
    if intensity <= 0.0 {
        return;
    }
    let w = img.width as f32;
    let h = img.height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let inv = 1.0 / (cx * cx + cy * cy).sqrt();
    let inner = (1.0 - softness * 0.8).clamp(0.0, 0.99);
    for y in 0..img.height {
        for x in 0..img.width {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let d = (dx * dx + dy * dy).sqrt() * inv;
            let t = smoothstep(inner, 1.0, d);
            let factor = 1.0 - intensity * t;
            let i = img.index(x, y);
            img.data[i] = clamp_u8(img.data[i] as f32 * factor);
            img.data[i + 1] = clamp_u8(img.data[i + 1] as f32 * factor);
            img.data[i + 2] = clamp_u8(img.data[i + 2] as f32 * factor);
        }
    }
}

pub fn scan_lines(img: &mut Bitmap, density: f32, intensity: f32, ctx: &FxContext) {
    if intensity <= 0.0 {
        return;
    }
    let h = img.height.max(1) as f32;
    // `density` is lines across the canvas height (period = height / density).
    let period = (h / density.max(1.0)).max(1.5);
    let phase = (ctx.time as f32) * 40.0;
    for y in 0..img.height {
        let wave = 0.5 + 0.5 * ((y as f32 + phase) * std::f32::consts::TAU / period).cos();
        let factor = 1.0 - intensity * 0.75 * (1.0 - wave);
        for x in 0..img.width {
            let i = img.index(x, y);
            img.data[i] = clamp_u8(img.data[i] as f32 * factor);
            img.data[i + 1] = clamp_u8(img.data[i + 1] as f32 * factor);
            img.data[i + 2] = clamp_u8(img.data[i + 2] as f32 * factor);
        }
    }
}

pub fn bloom(img: &mut Bitmap, threshold: f32, radius: f32, intensity: f32) {
    if intensity <= 0.0 {
        return;
    }
    let t = threshold.clamp(0.0, 0.98);
    let mut bright = Bitmap::new(img.width, img.height, [0, 0, 0, 0]);
    for y in 0..img.height {
        for x in 0..img.width {
            let c = img.get_u(x, y);
            let l = luma(c);
            if l > t {
                let k = ((l - t) / (1.0 - t)).powf(1.3);
                bright.set(
                    x as i32,
                    y as i32,
                    [
                        clamp_u8(c[0] as f32 * k),
                        clamp_u8(c[1] as f32 * k),
                        clamp_u8(c[2] as f32 * k),
                        255,
                    ],
                );
            }
        }
    }
    let glow = fast_blur(&bright, radius.max(0.5));
    for y in 0..img.height {
        for x in 0..img.width {
            let g = glow.get_u(x, y);
            let i = img.index(x, y);
            for ch in 0..3 {
                img.data[i + ch] =
                    clamp_u8(img.data[i + ch] as f32 + g[ch] as f32 * intensity * 1.4);
            }
        }
    }
}

fn sample_channel_shift(src: &Bitmap, x: f32, y: f32, dx: f32, dy: f32, channel_base: usize) -> u8 {
    // Samples a single colour channel from a shifted position.
    let sx = x + dx;
    let sy = y + dy;
    if sx < 0.0 || sy < 0.0 || sx >= src.width as f32 || sy >= src.height as f32 {
        return 0;
    }
    let c = src.sample_bilinear(sx + 0.5, sy + 0.5);
    c[channel_base]
}

pub fn chromatic(img: &mut Bitmap, offset_px: f32, angle_deg: f32) {
    if offset_px < 0.25 {
        return;
    }
    let src = img.clone();
    let w = src.width as f32;
    let h = src.height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let max_r = (cx * cx + cy * cy).sqrt().max(1.0);
    let (sa, ca) = angle_deg.to_radians().sin_cos();
    for y in 0..img.height {
        for x in 0..img.width {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            // Separation grows with distance from the centre for a lens look.
            let r = (((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() / max_r).clamp(0.0, 1.0);
            let d = offset_px * (0.25 + 0.75 * r);
            let dx = ca * d;
            let dy = sa * d;
            let i = img.index(x, y);
            img.data[i] = sample_channel_shift(&src, fx, fy, dx, dy, 0);
            img.data[i + 1] = src.get_clamped(x as i32, y as i32)[1];
            img.data[i + 2] = sample_channel_shift(&src, fx, fy, -dx, -dy, 2);
            img.data[i + 3] = src.get_clamped(x as i32, y as i32)[3];
        }
    }
}

pub fn rgb_split(img: &mut Bitmap, offset_px: f32, angle_deg: f32, radial: bool) {
    if offset_px < 0.25 {
        return;
    }
    let src = img.clone();
    if radial {
        let w = src.width as f32;
        let h = src.height as f32;
        let cx = w * 0.5;
        let cy = h * 0.5;
        let max_r = (cx * cx + cy * cy).sqrt().max(1.0);
        let k = offset_px / max_r;
        for y in 0..img.height {
            for x in 0..img.width {
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.5;
                let dx = fx - cx;
                let dy = fy - cy;
                let r = src.sample_bilinear(cx + dx * (1.0 + k) + 0.5, cy + dy * (1.0 + k) + 0.5);
                let b = src.sample_bilinear(cx + dx * (1.0 - k) + 0.5, cy + dy * (1.0 - k) + 0.5);
                let g = src.get_clamped(x as i32, y as i32);
                let i = img.index(x, y);
                img.data[i] = r[0];
                img.data[i + 1] = g[1];
                img.data[i + 2] = b[2];
                img.data[i + 3] = g[3];
            }
        }
    } else {
        let (sa, ca) = angle_deg.to_radians().sin_cos();
        let dx = ca * offset_px;
        let dy = sa * offset_px;
        for y in 0..img.height {
            for x in 0..img.width {
                let i = img.index(x, y);
                let r = src.sample_bilinear(x as f32 + 0.5 + dx, y as f32 + 0.5 + dy);
                let g = src.get_clamped(x as i32, y as i32);
                let b = src.sample_bilinear(x as f32 + 0.5 - dx, y as f32 + 0.5 - dy);
                img.data[i] = r[0];
                img.data[i + 1] = g[1];
                img.data[i + 2] = b[2];
                img.data[i + 3] = g[3];
            }
        }
    }
}

pub fn crt_curve(img: &mut Bitmap, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let k = amount * 0.32;
    let src = img.clone();
    let w = src.width as f32;
    let h = src.height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    for y in 0..img.height {
        for x in 0..img.width {
            let nx = (x as f32 + 0.5 - cx) / cx;
            let ny = (y as f32 + 0.5 - cy) / cy;
            let r2 = nx * nx + ny * ny;
            let f = 1.0 + k * r2;
            let sx = cx + nx * f * cx + 0.5 * (nx * f) + 0.5 - 0.5;
            let sy = cy + ny * f * cy + 0.5;
            let sx = sx - 0.5 * (nx * f);
            let c = if sx < 0.5 || sy < 0.5 || sx >= w - 0.5 || sy >= h - 0.5 {
                [0, 0, 0, 255]
            } else {
                src.sample_bilinear(sx, sy)
            };
            img.set(x as i32, y as i32, c);
        }
    }
}

pub fn glitch(img: &mut Bitmap, intensity: f32, block_h: f32, seed: u32, ctx: &FxContext) {
    if intensity <= 0.0 {
        return;
    }
    let src = img.clone();
    let w = src.width as i32;
    let h = src.height as i32;
    let bh = block_h.max(2.0) as i32;
    let rows = (h + bh - 1) / bh;
    let glitching = (rows as f32 * intensity * 0.45) as i32;
    for r in 0..glitching.max(1) {
        let idx = (hash2(r, 17, seed) * rows as f32) as i32 % rows.max(1);
        let y0 = idx * bh;
        let y1 = (y0 + bh).min(h);
        let band = 1 + (hash2(r, 31, seed) * 3.0) as i32;
        for b in 0..band {
            let off =
                ((hash2(r, b, seed.wrapping_add(5)) - 0.5) * intensity * w as f32 * 0.35) as i32;
            let inv = hash2(r, b, seed.wrapping_add(9)) < intensity * 0.12;
            for y in y0..y1 {
                for x in 0..w {
                    let sx = (x + off).rem_euclid(w);
                    let mut c = src.get_u(sx as u32, y as u32);
                    if inv {
                        c[0] = 255 - c[0];
                        c[2] = 255 - c[2];
                    }
                    img.set(x, y, c);
                }
            }
        }
    }
    // A few corrupted blocks.
    let blocks = (intensity * 10.0) as i32;
    for b in 0..blocks {
        let bw = ((hash2(b, 1, seed) * 0.25 + 0.05) * w as f32) as i32;
        let bh2 = ((hash2(b, 2, seed) * 0.12 + 0.02) * h as f32) as i32;
        let x0 = (hash2(b, 3, seed) * w as f32) as i32;
        let y0 = (hash2(b, 4, seed) * h as f32) as i32;
        let shift = ((hash2(b, 5, seed) - 0.5) * intensity * 90.0) as i32;
        for y in y0..(y0 + bh2).min(h) {
            for x in x0..(x0 + bw).min(w) {
                if x < 0 || y < 0 {
                    continue;
                }
                let c = src.get_clamped(x + shift, y + (shift / 3));
                img.set(x, y, c);
            }
        }
    }
    // Animated phase: occasional full-frame channel slips while animating.
    if ctx.frame > 0 && hash2(0, 0, seed) < intensity * 0.25 {
        let dx = (hash2(1, 0, seed) - 0.5) * intensity * 24.0;
        rgb_split(
            img,
            dx.abs() + 1.0,
            if dx > 0.0 { 0.0 } else { 180.0 },
            false,
        );
    }
}

pub fn film_grain(img: &mut Bitmap, intensity: f32, frame: u64) {
    if intensity <= 0.0 {
        return;
    }
    let amp = intensity * 70.0;
    let seed = (frame as u32).wrapping_mul(0x85eb_ca6b) ^ 0x1234_5678;
    for y in 0..img.height {
        for x in 0..img.width {
            let n = (hash2(x as i32, y as i32, seed) - 0.5) * 2.0 * amp;
            let n2 = (hash2(x as i32, y as i32, seed ^ 0xabcd) - 0.5) * amp * 0.4;
            let i = img.index(x, y);
            img.data[i] = clamp_u8(img.data[i] as f32 + n + n2);
            img.data[i + 1] = clamp_u8(img.data[i + 1] as f32 + n);
            img.data[i + 2] = clamp_u8(img.data[i + 2] as f32 + n - n2);
        }
    }
}

pub fn pixelate(img: &mut Bitmap, pixel_size: f32, roundness: f32) {
    let bs = pixel_size.round().max(1.0) as i32;
    if bs <= 1 && roundness <= 0.0 {
        return;
    }
    let src = img.clone();
    let w = img.width as i32;
    let h = img.height as i32;
    for by in (0..h).step_by(bs as usize) {
        for bx in (0..w).step_by(bs as usize) {
            let x1 = (bx + bs).min(w);
            let y1 = (by + bs).min(h);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for y in by..y1 {
                for x in bx..x1 {
                    let c = src.get_u(x as u32, y as u32);
                    for ch in 0..4 {
                        acc[ch] += c[ch] as u32;
                    }
                    n += 1;
                }
            }
            let avg = [
                clamp_u8(acc[0] as f32 / n as f32),
                clamp_u8(acc[1] as f32 / n as f32),
                clamp_u8(acc[2] as f32 / n as f32),
                clamp_u8(acc[3] as f32 / n as f32),
            ];
            if roundness <= 0.0 {
                for y in by..y1 {
                    for x in bx..x1 {
                        img.set(x, y, avg);
                    }
                }
            } else {
                let cxm = (bx + x1) as f32 * 0.5 - 0.5;
                let cym = (by + y1) as f32 * 0.5 - 0.5;
                let rad = bs as f32 * 0.5 * (1.0 - roundness * 0.45);
                for y in by..y1 {
                    for x in bx..x1 {
                        let d = ((x as f32 - cxm).powi(2) + (y as f32 - cym).powi(2)).sqrt();
                        let cov = (rad - d + 0.5).clamp(0.0, 1.0);
                        let base = src.get_u(x as u32, y as u32);
                        let c = [
                            clamp_u8(base[0] as f32 * (1.0 - cov) + avg[0] as f32 * cov),
                            clamp_u8(base[1] as f32 * (1.0 - cov) + avg[1] as f32 * cov),
                            clamp_u8(base[2] as f32 * (1.0 - cov) + avg[2] as f32 * cov),
                            base[3],
                        ];
                        img.set(x, y, c);
                    }
                }
            }
        }
    }
}

/// Draw a rotated square grid coordinate lookup: returns the cell index for a
/// pixel at (x, y) in a grid rotated by `angle_deg`.
#[inline]
pub fn rotated_cell(x: f32, y: f32, cell: f32, angle_deg: f32) -> (f32, f32) {
    let (s, c) = angle_deg.to_radians().sin_cos();
    let rx = x * c + y * s;
    let ry = -x * s + y * c;
    let u = (rx / cell).floor();
    let v = (ry / cell).floor();
    let fx = rx - (u + 0.5) * cell;
    let fy = ry - (v + 0.5) * cell;
    (fx, fy)
}

pub fn halftone(img: &mut Bitmap, cell_size: f32, angle_deg: f32, shape: &str) {
    let cell = cell_size.max(1.5);
    let src = img.clone();
    let (s, c) = angle_deg.to_radians().sin_cos();
    let w = img.width as i32;
    let h = img.height as i32;
    let diag = ((src.width * src.width + src.height * src.height) as f32).sqrt();
    let n = (diag / cell).ceil() as i32 + 2;
    let cx0 = src.width as f32 * 0.5;
    let cy0 = src.height as f32 * 0.5;
    // Dark backdrop so the dots read as ink on paper.
    for px in img.data.chunks_exact_mut(4) {
        px[0] = 12;
        px[1] = 12;
        px[2] = 14;
        px[3] = 255;
    }
    let half = cell * 0.5;
    for gy in -n..n {
        for gx in -n..n {
            let u = gx as f32 * cell;
            let v = gy as f32 * cell;
            let px = cx0 + u * c - v * s;
            let py = cy0 + u * s + v * c;
            if px < -cell
                || py < -cell
                || px > src.width as f32 + cell
                || py > src.height as f32 + cell
            {
                continue;
            }
            let sample = src.sample_bilinear(px + 0.5, py + 0.5);
            let l = luma(sample);
            let radius = half * (0.15 + 0.95 * l.sqrt());
            let col = [sample[0], sample[1], sample[2], 255];
            let x0 = (px - half).floor() as i32;
            let y0 = (py - half).floor() as i32;
            let x1 = (px + half).ceil() as i32;
            let y1 = (py + half).ceil() as i32;
            for y in y0..=y1 {
                if y < 0 || y >= h {
                    continue;
                }
                for x in x0..=x1 {
                    if x < 0 || x >= w {
                        continue;
                    }
                    let lx = x as f32 - px;
                    let ly = y as f32 - py;
                    let inside = match shape {
                        "square" => lx.abs().max(ly.abs()) <= radius,
                        "diamond" => lx.abs() + ly.abs() <= radius * 1.25,
                        _ => lx * lx + ly * ly <= radius * radius,
                    };
                    if inside {
                        let cov = match shape {
                            "square" => (radius - lx.abs().max(ly.abs()) + 0.5).clamp(0.0, 1.0),
                            "diamond" => ((radius * 1.25 - (lx.abs() + ly.abs())) * 0.7 + 0.5)
                                .clamp(0.0, 1.0),
                            _ => ((radius - (lx * lx + ly * ly).sqrt()) + 0.5).clamp(0.0, 1.0),
                        };
                        let i = img.index(x as u32, y as u32);
                        img.data[i] =
                            clamp_u8(img.data[i] as f32 * (1.0 - cov) + col[0] as f32 * cov);
                        img.data[i + 1] =
                            clamp_u8(img.data[i + 1] as f32 * (1.0 - cov) + col[1] as f32 * cov);
                        img.data[i + 2] =
                            clamp_u8(img.data[i + 2] as f32 * (1.0 - cov) + col[2] as f32 * cov);
                    }
                }
            }
        }
    }
}

pub fn reduce_noise(img: &mut Bitmap, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let src = img.clone();
    let w = src.width as i32;
    let h = src.height as i32;
    let mut buf = [[0u8; 4]; 9];
    for y in 0..h {
        for x in 0..w {
            let mut n = 0;
            for (dy, row) in (-1..=1).enumerate() {
                for dx in -1..=1 {
                    buf[n] = src.get_clamped(x + dx, y + dy as i32 - 1 + 1);
                    let _ = row;
                    n += 1;
                }
            }
            // Recompute properly in a simple 3x3 window.
            let mut k = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    buf[k] = src.get_clamped(x + dx, y + dy);
                    k += 1;
                }
            }
            let med = |ch: usize| -> u8 {
                let mut v: [u8; 9] = [0; 9];
                for i in 0..9 {
                    v[i] = buf[i][ch];
                }
                v.sort_unstable();
                v[4]
            };
            let m = [med(0), med(1), med(2), med(3)];
            let o = src.get_u(x as u32, y as u32);
            let mix = |a: u8, b: u8| clamp_u8(a as f32 * (1.0 - strength) + b as f32 * strength);
            img.set(
                x,
                y,
                [mix(o[0], m[0]), mix(o[1], m[1]), mix(o[2], m[2]), o[3]],
            );
        }
    }
}

pub fn diffuse(img: &mut Bitmap, radius_px: f32, frame: u64) {
    if radius_px < 0.25 {
        return;
    }
    let src = img.clone();
    let seed = (frame as u32).wrapping_mul(0x9e37_79b1) ^ 0x51ed_270b;
    for y in 0..img.height as i32 {
        for x in 0..img.width as i32 {
            let a = hash2(x, y, seed) * std::f32::consts::TAU;
            let r = hash2(x, y, seed ^ 0x7777).sqrt() * radius_px;
            let sx = x as f32 + a.cos() * r;
            let sy = y as f32 + a.sin() * r;
            let c = src.sample_bilinear(
                sx.clamp(0.0, src.width as f32 - 1.0) + 0.5,
                sy.clamp(0.0, src.height as f32 - 1.0) + 0.5,
            );
            img.set(x, y, c);
        }
    }
}

pub fn threshold(img: &mut Bitmap, level: f32, softness: f32) {
    let edge = (softness * 0.5).max(0.001);
    for px in img.data.chunks_exact_mut(4) {
        let l = luma([px[0], px[1], px[2], px[3]]);
        let v = if softness <= 0.0 {
            if l >= level {
                255
            } else {
                0
            }
        } else {
            clamp_u8(smoothstep(level - edge, level + edge, l) * 255.0)
        };
        px[0] = v;
        px[1] = v;
        px[2] = v;
    }
}

pub fn fragment(img: &mut Bitmap, block: f32, amount: f32, frame: u64) {
    if amount <= 0.0 {
        return;
    }
    let src = img.clone();
    let bs = block.max(2.0) as i32;
    let w = img.width as i32;
    let h = img.height as i32;
    let seed = (frame as u32).wrapping_mul(0x045d_9f3b) ^ 0x2468_ace1;
    let max_shift = (block * 6.0 * amount).max(2.0);
    for by in (0..h).step_by(bs as usize) {
        for bx in (0..w).step_by(bs as usize) {
            let ghost = hash2(bx / bs, by / bs, seed) < amount * 0.55;
            if !ghost {
                continue;
            }
            let ox = ((hash2(bx / bs, by / bs, seed ^ 0x1) - 0.5) * 2.0 * max_shift) as i32;
            let oy = ((hash2(bx / bs, by / bs, seed ^ 0x2) - 0.5) * 2.0 * max_shift) as i32;
            for y in by..(by + bs).min(h) {
                for x in bx..(bx + bs).min(w) {
                    let c = src.get_clamped(x + ox, y + oy);
                    img.set(x, y, c);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn ascii_overlay(
    img: &mut Bitmap,
    level: f32,
    char_px: f32,
    angle: f32,
    contrast: f32,
    mode: &str,
    ctx: &FxContext,
) {
    let atlas = GlyphAtlas::shared();
    let cw = atlas.advance('M', char_px).max(char_px * 0.5);
    let ch = char_px * 1.25;
    let ramp: Vec<char> = RAMP_STANDARD.chars().collect();
    let src = img.clone();
    let edges = if mode == "edge" {
        Some(crate::blurs::sobel_magnitude(&src))
    } else {
        None
    };
    let cols = (img.width as f32 / cw).ceil() as i32;
    let rows = (img.height as f32 / ch).ceil() as i32;
    let cx = img.width as f32 * 0.5;
    let cy = img.height as f32 * 0.5;
    let (sa, ca) = angle.to_radians().sin_cos();
    let gamma = 0.5 + contrast * 1.5;
    for r in 0..rows {
        for c in 0..cols {
            let x0 = c as f32 * cw;
            let y0 = r as f32 * ch;
            // Rotated sampling grid for the angular preference.
            let scx = x0 + cw * 0.5 - cx;
            let scy = y0 + ch * 0.5 - cy;
            let sx = cx + scx * ca - scy * sa;
            let sy = cy + scx * sa + scy * ca;
            let sample = src.sample_bilinear(
                sx.clamp(0.0, src.width as f32 - 1.0) + 0.5,
                sy.clamp(0.0, src.height as f32 - 1.0) + 0.5,
            );
            let mut l = luma(sample).powf(gamma);
            if mode == "background" {
                l = 1.0 - l;
            }
            if let Some(ed) = &edges {
                let ix = (sx.clamp(0.0, src.width as f32 - 1.0)) as u32;
                let iy = (sy.clamp(0.0, src.height as f32 - 1.0)) as u32;
                let e = ed[(iy * src.width + ix) as usize];
                if e < 0.08 + level * 0.35 {
                    continue;
                }
            }
            if mode == "background" && l < 0.35 {
                continue;
            }
            let idx = (l * ramp.len() as f32).floor() as usize;
            let chr = ramp[idx.min(ramp.len() - 1)];
            if chr == ' ' {
                continue;
            }
            let px_size = char_px * 1.12;
            let mut col = [
                clamp_u8(sample[0] as f32 * 1.15 + 20.0),
                clamp_u8(sample[1] as f32 * 1.15 + 20.0),
                clamp_u8(sample[2] as f32 * 1.15 + 20.0),
                255,
            ];
            if mode == "edge" {
                col = [235, 255, 240, 255];
            } else if mode == "background" {
                col = [
                    sample[0].saturating_div(2),
                    sample[1].saturating_div(2),
                    sample[2].saturating_div(2),
                    255,
                ];
            }
            let g = atlas.glyph(chr, px_size);
            let ox = x0 + (cw - g.advance) * 0.5 + g.left;
            let oy = y0 + ch * 0.5 - g.height as f32 * 0.5 - g.top * 0.0 + char_px * 0.36;
            let baseline = oy - (g.height as f32) * 0.0;
            let _ = baseline;
            glyph_core::font::stamp_glyph_mask(
                img,
                &g,
                ox,
                y0 + (ch - g.height as f32) * 0.5,
                col,
                0.85,
            );
            let _ = (ctx, oy);
        }
    }
}

pub fn film_dust(img: &mut Bitmap, amount: f32, size: f32, frame: u64) {
    if amount <= 0.0 {
        return;
    }
    let w = img.width as i32;
    let h = img.height as i32;
    let seed = (frame as u32).wrapping_mul(0x27d4_eb2d) ^ 0x1656_67b1;
    let area = (w as f64 * h as f64) as f32;
    let specks = (area / 9000.0 * amount * 6.0) as i32;
    let rad = size.max(1.0);
    for i in 0..specks {
        let x = (hash2(i, 1, seed) * w as f32) as i32;
        let y = (hash2(i, 2, seed) * h as f32) as i32;
        let bright = hash2(i, 3, seed) > 0.45;
        let r = rad * (0.5 + hash2(i, 4, seed) * 0.8);
        let ri = r.ceil() as i32;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let cov = ((r - d) + 0.5).clamp(0.0, 1.0) * amount;
                if cov > 0.0 {
                    let c = if bright {
                        [250, 245, 230, 255]
                    } else {
                        [15, 12, 10, 255]
                    };
                    img.blend_coverage(x + dx, y + dy, c, cov * 0.8);
                }
            }
        }
    }
    // A couple of vertical scratches.
    let scratches = 1 + (amount * 3.0) as i32;
    for s in 0..scratches {
        if hash2(s, 9, seed) > amount * 1.4 {
            continue;
        }
        let x = (hash2(s, 10, seed) * w as f32) as i32;
        let y0 = (hash2(s, 11, seed) * 0.3 * h as f32) as i32;
        let y1 = (h as f32 * (0.7 + 0.3 * hash2(s, 12, seed))) as i32;
        for y in y0..y1.min(h) {
            if ((y as f32 * 0.08 + s as f32).sin() * 0.5 + 0.5) > 0.2 {
                img.blend(x, y, [245, 240, 225, 90]);
                img.blend(x + 1, y, [245, 240, 225, 40]);
            }
        }
    }
}

pub fn noise(img: &mut Bitmap, amount: f32, grain: f32, colour: bool, frame: u64) {
    if amount <= 0.0 {
        return;
    }
    let amp = amount * 100.0;
    let g = grain.max(1.0);
    let seed = (frame as u32).wrapping_mul(0x2545_f491) ^ 0x0bad_c0de;
    for y in 0..img.height {
        for x in 0..img.width {
            let gx = (x as f32 / g).floor() as i32;
            let gy = (y as f32 / g).floor() as i32;
            let n = (hash2(gx, gy, seed) - 0.5) * 2.0 * amp;
            let i = img.index(x, y);
            if colour {
                for ch in 0..3 {
                    img.data[i + ch] = clamp_u8(
                        img.data[i + ch] as f32
                            + (hash2(gx, gy, seed.wrapping_add(ch as u32 * 101)) - 0.5) * 2.0 * amp,
                    );
                }
            } else {
                for ch in 0..3 {
                    img.data[i + ch] = clamp_u8(img.data[i + ch] as f32 + n);
                }
            }
        }
    }
}
