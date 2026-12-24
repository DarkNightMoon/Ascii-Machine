//! Blur kernels shared by the blur effects, the blur/printer styles and the
//! glass/material modes.

use glyph_core::color::clamp_u8;
use glyph_core::Bitmap;

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let radius = (sigma * 3.0).ceil().max(1.0) as i32;
    let mut k = Vec::with_capacity((radius * 2 + 1) as usize);
    let mut sum = 0.0;
    for i in -radius..=radius {
        let x = i as f32;
        let w = (-(x * x) / (2.0 * sigma * sigma)).exp();
        k.push(w);
        sum += w;
    }
    for w in &mut k {
        *w /= sum;
    }
    k
}

/// Separable Gaussian blur with clamped edges. `sigma` is in pixels.
pub fn gaussian_blur(src: &Bitmap, sigma: f32) -> Bitmap {
    if sigma < 0.35 || src.width == 0 || src.height == 0 {
        return src.clone();
    }
    let sigma = sigma.min(120.0);
    let k = gaussian_kernel(sigma);
    let r = (k.len() / 2) as i32;
    let w = src.width as i32;
    let h = src.height as i32;
    let mut tmp = vec![0f32; src.data.len()];
    // Horizontal pass into tmp (f32 for precision).
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for (i, kw) in k.iter().enumerate() {
                let sx = (x + i as i32 - r).clamp(0, w - 1);
                let c = src.get_u(sx as u32, y as u32);
                for ch in 0..4 {
                    acc[ch] += c[ch] as f32 * kw;
                }
            }
            let idx = ((y * w + x) * 4) as usize;
            tmp[idx..idx + 4].copy_from_slice(&acc);
        }
    }
    // Vertical pass back into a bitmap.
    let mut out = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for (i, kw) in k.iter().enumerate() {
                let sy = (y + i as i32 - r).clamp(0, h - 1);
                let idx = ((sy * w + x) * 4) as usize;
                for ch in 0..4 {
                    acc[ch] += tmp[idx + ch] * kw;
                }
            }
            let o = out.index(x as u32, y as u32);
            for ch in 0..4 {
                out.data[o + ch] = clamp_u8(acc[ch]);
            }
        }
    }
    out
}

/// Fast approximate Gaussian for large radii: three box blurs.
pub fn fast_blur(src: &Bitmap, radius: f32) -> Bitmap {
    let r = radius.max(0.0);
    if r < 0.8 {
        return src.clone();
    }
    if r <= 12.0 {
        return gaussian_blur(src, r / 2.0 + 0.3);
    }
    // Box radius for 3 passes approximating sigma = r/2.
    let sigma = r / 2.0;
    let box_r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() / 2.0).max(1.0)) as i32;
    let mut cur = src.clone();
    for _ in 0..3 {
        cur = box_blur(&cur, box_r);
    }
    cur
}

pub fn box_blur(src: &Bitmap, radius: i32) -> Bitmap {
    if radius < 1 || src.width == 0 || src.height == 0 {
        return src.clone();
    }
    let w = src.width as i32;
    let h = src.height as i32;
    let mut tmp = vec![0u8; src.data.len()];
    let win = (radius * 2 + 1) as f32;
    for y in 0..h {
        let mut acc = [0f32; 4];
        for i in -radius..=radius {
            let c = src.get_u(i.clamp(0, w - 1) as u32, y as u32);
            for ch in 0..4 {
                acc[ch] += c[ch] as f32;
            }
        }
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            for ch in 0..4 {
                tmp[idx + ch] = clamp_u8(acc[ch] / win);
            }
            let out_x = (x - radius).clamp(0, w - 1);
            let in_x = (x + radius + 1).clamp(0, w - 1);
            let co = src.get_u(out_x as u32, y as u32);
            let ci = src.get_u(in_x as u32, y as u32);
            for ch in 0..4 {
                acc[ch] += ci[ch] as f32 - co[ch] as f32;
            }
        }
    }
    let mut out = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    for x in 0..w {
        let mut acc = [0f32; 4];
        for i in -radius..=radius {
            let y = i.clamp(0, h - 1);
            let idx = ((y * w + x) * 4) as usize;
            for ch in 0..4 {
                acc[ch] += tmp[idx + ch] as f32;
            }
        }
        for y in 0..h {
            let idx = ((y * w + x) * 4) as usize;
            for ch in 0..4 {
                out.data[idx + ch] = clamp_u8(acc[ch] / win);
            }
            let out_y = (y - radius).clamp(0, h - 1);
            let in_y = (y + radius + 1).clamp(0, h - 1);
            let io = ((out_y * w + x) * 4) as usize;
            let ii = ((in_y * w + x) * 4) as usize;
            for ch in 0..4 {
                acc[ch] += tmp[ii + ch] as f32 - tmp[io + ch] as f32;
            }
        }
    }
    out
}

/// Directional motion blur: averages `length` samples along `angle_deg`.
pub fn motion_blur(src: &Bitmap, length: f32, angle_deg: f32) -> Bitmap {
    let len = length.max(0.0);
    if len < 0.6 {
        return src.clone();
    }
    let steps = ((len * 2.0).ceil() as i32).clamp(2, 96);
    let rad = angle_deg.to_radians();
    let (dx, dy) = (rad.cos(), rad.sin());
    let mut out = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    for y in 0..src.height as i32 {
        for x in 0..src.width as i32 {
            let mut acc = [0f32; 4];
            for s in 0..steps {
                let t = (s as f32 / (steps - 1) as f32 - 0.5) * len;
                let c = src.get_clamped(x + (dx * t).round() as i32, y + (dy * t).round() as i32);
                for ch in 0..4 {
                    acc[ch] += c[ch] as f32;
                }
            }
            let o = [
                clamp_u8(acc[0] / steps as f32),
                clamp_u8(acc[1] / steps as f32),
                clamp_u8(acc[2] / steps as f32),
                clamp_u8(acc[3] / steps as f32),
            ];
            out.set(x, y, o);
        }
    }
    out
}

/// Radial zoom blur around a centre; `zoom=false` gives a spin blur.
pub fn radial_blur(src: &Bitmap, amount_px: f32, cx: f32, cy: f32, zoom: bool) -> Bitmap {
    if amount_px < 0.5 {
        return src.clone();
    }
    let steps = 16;
    let mut out = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    let max_r = (src.width.max(src.height) as f32) * 0.75;
    for y in 0..src.height as i32 {
        for x in 0..src.width as i32 {
            let mut acc = [0f32; 4];
            for s in 0..steps {
                let t = s as f32 / (steps - 1) as f32;
                let (sx, sy) = if zoom {
                    let k = 1.0 + (amount_px / max_r) * t;
                    (cx + (x as f32 - cx) * k, cy + (y as f32 - cy) * k)
                } else {
                    let ang = (amount_px / max_r) * t;
                    let (sn, cs) = ang.sin_cos();
                    let rx = x as f32 - cx;
                    let ry = y as f32 - cy;
                    (cx + rx * cs - ry * sn, cy + rx * sn + ry * cs)
                };
                let c = src.sample_bilinear(sx + 0.5, sy + 0.5);
                for ch in 0..4 {
                    acc[ch] += c[ch] as f32;
                }
            }
            let o = [
                clamp_u8(acc[0] / steps as f32),
                clamp_u8(acc[1] / steps as f32),
                clamp_u8(acc[2] / steps as f32),
                clamp_u8(acc[3] / steps as f32),
            ];
            out.set(x, y, o);
        }
    }
    out
}

/// Tilt-shift: a sharp horizontal band with Gaussian blur that grows away
/// from it, plus a small saturation lift inside the focus band.
pub fn tilt_shift(
    src: &Bitmap,
    radius: f32,
    focus_y_pct: f32,
    focus_width_pct: f32,
    falloff_pct: f32,
) -> Bitmap {
    let blurred = fast_blur(src, radius);
    let w = src.width as f32;
    let h = src.height as f32;
    let fy = focus_y_pct.clamp(0.0, 100.0) / 100.0 * h;
    let half = (focus_width_pct.clamp(0.5, 100.0) / 100.0 * h * 0.5).max(0.5);
    let fall = (falloff_pct.clamp(1.0, 100.0) / 100.0 * h).max(1.0);
    let mut out = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    for y in 0..src.height {
        let dy = (y as f32 - fy).abs();
        let t = if dy <= half {
            0.0
        } else {
            ((dy - half) / fall).clamp(0.0, 1.0)
        };
        let t = t * t * (3.0 - 2.0 * t);
        for x in 0..src.width {
            let a = src.get_u(x, y);
            let b = blurred.get_u(x, y);
            let mix = |i: usize| -> u8 { clamp_u8(a[i] as f32 * (1.0 - t) + b[i] as f32 * t) };
            let mut c = [mix(0), mix(1), mix(2), mix(3)];
            if t < 0.5 {
                // Saturation boost in the focus band.
                let l = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
                let k = 1.0 + (1.0 - t * 2.0) * 0.18;
                for ch in c.iter_mut().take(3) {
                    *ch = clamp_u8(l + (*ch as f32 - l) * k);
                }
            }
            out.set(x as i32, y as i32, c);
        }
    }
    let _ = w;
    out
}

/// Unsharp mask: `amount` 0..1.
pub fn unsharp(src: &Bitmap, amount: f32) -> Bitmap {
    let blurred = gaussian_blur(src, 1.2);
    let mut out = src.clone();
    for (i, px) in out.data.chunks_exact_mut(4).enumerate() {
        let b = &blurred.data[i * 4..i * 4 + 4];
        for ch in 0..3 {
            px[ch] = clamp_u8(px[ch] as f32 + (px[ch] as f32 - b[ch] as f32) * amount);
        }
    }
    out
}

/// Sobel gradient magnitude on luminance, returned as a 0..=1 map.
pub fn sobel_magnitude(src: &Bitmap) -> Vec<f32> {
    let w = src.width as i32;
    let h = src.height as i32;
    let mut lum = vec![0f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            lum[(y * w + x) as usize] = glyph_core::color::luma(src.get_u(x as u32, y as u32));
        }
    }
    let mut out = vec![0f32; (w * h) as usize];
    let at = |x: i32, y: i32| lum[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    for y in 0..h {
        for x in 0..w {
            let gx = -at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1)
                + at(x + 1, y - 1)
                + 2.0 * at(x + 1, y)
                + at(x + 1, y + 1);
            let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)
                + at(x - 1, y + 1)
                + 2.0 * at(x, y + 1)
                + at(x + 1, y + 1);
            out[(y * w + x) as usize] = ((gx * gx + gy * gy).sqrt() / 4.0).clamp(0.0, 1.0);
        }
    }
    out
}
