//! Glitch and signal render modes: crt, pixel_sort, forensics, glitch,
//! datamosh, lofi, rgb_split, scanline, thermal and beacon.

use crate::helpers::*;
use crate::RCtx;
use glyph_core::{luma, Bitmap, State};

#[inline]
fn ch(c: [u8; 4], i: usize) -> f32 {
    c[i] as f32
}

fn sample_shift(src: &Bitmap, x: i32, y: i32, dx: i32) -> [u8; 4] {
    if dx == 0 {
        src.get_clamped(x, y)
    } else {
        src.get_clamped(x + dx, y)
    }
}

pub fn crt(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let curv = st.f32("curvature") / 100.0;
    let scan = st.f32("scanlineIntensity") / 100.0;
    let density = (st.f32("scanlineDensity") / 240.0).max(0.25) * (h as f32 / 270.0).max(0.5);
    let phosphor = st.f32("phosphor") / 100.0;
    let noise = st.f32("noiseAmount") / 100.0;
    let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 - cx) / cx;
            let ny = (y as f32 - cy) / cy;
            let k = 1.0 + curv * 0.28 * (nx * nx + ny * ny);
            let sx = cx + (x as f32 - cx) * k;
            let sy = cy + (y as f32 - cy) * k;
            let mut c = if sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < h as f32 {
                src.sample_bilinear(sx, sy)
            } else {
                [0, 0, 0, 255]
            };
            // Phosphor triad (RGB stripe mask).
            let mask = (x % 3) as f32;
            let boost = 1.0 + phosphor * 0.9;
            for i in 0..3 {
                let m = if mask as i32 == i {
                    boost
                } else {
                    1.0 - phosphor * 0.55
                };
                c[i as usize] = (ch(c, i as usize) * m).clamp(0.0, 255.0) as u8;
            }
            // Scanlines.
            let line = ((y as f32 * density).sin() * 0.5 + 0.5).powf(1.5);
            let f = 1.0 - scan * 0.65 * line;
            // Vignette at the curved corners.
            let edge = (1.0 - curv * 0.6 * (nx * nx + ny * ny)).clamp(0.0, 1.0);
            let n = (hash2(x, y, 5) - 0.5) * noise * 60.0;
            out.set(
                x,
                y,
                [
                    (c[0] as f32 * f * edge + n).clamp(0.0, 255.0) as u8,
                    (c[1] as f32 * f * edge + n).clamp(0.0, 255.0) as u8,
                    (c[2] as f32 * f * edge + n).clamp(0.0, 255.0) as u8,
                    255,
                ],
            );
        }
    }
    out
}

pub fn pixel_sort(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    // `brightness` shifts the luma cutoff: positive sorts darker runs too.
    let thresh = (st.f32("threshold") / 100.0 + st.f32("brightness") / 250.0).clamp(0.0, 1.0);
    let vertical = st.str("direction") == "vertical";
    let axis = if vertical { h } else { w };
    let maxlen = ((st.f32("sortLength") / 100.0) * axis as f32).max(2.0) as i32;
    let lines = if vertical { w } else { h };
    for line in 0..lines {
        // Collect runs of pixels above the luma threshold along the sort axis.
        let mut a = 0i32;
        while a < axis {
            let mut run = Vec::new();
            let mut aa = a;
            while aa < axis && run.len() < maxlen as usize {
                let c = if vertical {
                    src.get_clamped(line, aa)
                } else {
                    src.get_clamped(aa, line)
                };
                if luma(c) > thresh {
                    run.push((aa, c));
                    aa += 1;
                } else {
                    break;
                }
            }
            if run.len() > 1 {
                run.sort_by(|a, b| {
                    let (la, lb) = (luma(a.1), luma(b.1));
                    la.partial_cmp(&lb).unwrap_or(std::cmp::Ordering::Equal)
                });
                for &(pos, c) in &run {
                    if vertical {
                        out.set(line, pos, c);
                    } else {
                        out.set(pos, line, c);
                    }
                }
                a = aa;
            } else {
                a += 1;
            }
        }
    }
    let _ = ctx;
    out
}

pub fn forensics(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let contrast = 1.0 + st.f32("threshold") / 100.0 * 1.2;
    let sharpen = glyph_effects::blurs::unsharp(src, 0.8 + st.f32("intensity") / 100.0 * 1.2);
    let grain = st.f32("noiseAmount") / 100.0 * 22.0;
    for y in 0..h {
        for x in 0..w {
            let c = sharpen.get_u(x, y);
            let l = ((luma(c) - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
            let n = (hash2(x, y, 71) - 0.5) * grain;
            let v = ((l * 240.0 + n) * 1.0).clamp(0.0, 255.0);
            // Slight cool forensic white balance.
            out.set(x, y, [(v * 0.94) as u8, (v * 0.98) as u8, v as u8, 255]);
        }
    }
    let _ = ctx;
    out
}

pub fn glitch(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let slices = st.i32("sliceCount").clamp(1, 100);
    let shift = st.f32("shiftAmount") / 100.0;
    let rgb = (st.f32("rgbShift") * ctx.scale()).round() as i32;
    let block = st.f32("blockCorruption") / 100.0;
    let seed = st.i32("seed") as u32 + (ctx.frame as u32).wrapping_mul(7919);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let mut row_shift = vec![0i32; h as usize];
    let slice_h = (h as f32 / slices as f32).max(1.0);
    for s in 0..slices {
        let y0 = (s as f32 * slice_h) as i32;
        let y1 = (((s + 1) as f32 * slice_h) as i32).min(h);
        let active = hash2(s, 0, seed) > 0.45;
        let dx = if active {
            ((hash2(s, 1, seed) - 0.5) * 2.0 * shift * (w as f32 * 0.35)) as i32
        } else {
            0
        };
        for y in y0..y1 {
            row_shift[y as usize] = dx;
        }
    }
    for y in 0..h {
        let dx = row_shift[y as usize] + ((y as f32 / 3.0).sin() * shift * 1.5) as i32;
        for x in 0..w {
            let r = src.get_clamped(x - dx + rgb, y);
            let g = src.get_clamped(x - dx, y);
            let b = src.get_clamped(x - dx - rgb, y);
            out.set(x, y, [r[0], g[1], b[2], 255]);
        }
    }
    // Block corruption: paste displaced blocks.
    if block > 0.0 {
        let bw = (18.0 * ctx.scale()).max(4.0) as i32;
        let bh = (8.0 * ctx.scale()).max(3.0) as i32;
        let cols = w / bw;
        let rows = h / bh;
        let nblocks = (cols * rows) as f32 * block * 0.35;
        for i in 0..nblocks as i32 {
            let bx = (hash2(i, 2, seed) * cols as f32) as i32;
            let by = (hash2(i, 3, seed) * rows as f32) as i32;
            let sx = (hash2(i, 4, seed) * cols as f32) as i32;
            let sy = (hash2(i, 5, seed) * rows as f32) as i32;
            let src_r = src.crop(sx * bw, sy * bh, bw as u32, bh as u32);
            out.blit(&src_r, bx * bw, by * bh);
        }
    }
    // Occasional static line.
    let line_y = (hash2(ctx.frame as i32, 9, seed) * h as f32) as i32;
    for x in 0..w {
        let c = out.get_clamped(x, line_y);
        out.set(
            x,
            line_y,
            [
                (c[0] as u16 + 70).min(255) as u8,
                (c[1] as u16 + 90).min(255) as u8,
                (c[2] as u16 + 120).min(255) as u8,
                255,
            ],
        );
    }
    out
}

pub fn datamosh(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let block = st.f32("blockCorruption") / 100.0;
    let shift = (st.f32("shiftAmount") / 100.0 * 40.0 * ctx.scale()).round() as i32;
    let bw = (st.f32("blockSize") * 2.0 * ctx.scale()).max(4.0) as i32;
    let bh = (bw as f32 * 0.5).max(3.0) as i32;
    let seed = st.i32("seed") as u32 + (ctx.frame as u32).wrapping_mul(131);
    let cols = (w + bw - 1) / bw;
    let rows = (h + bh - 1) / bh;
    for by in 0..rows {
        let row_drift =
            ((hash2(0, by, seed) - 0.5) * 2.0 * shift as f32 * (by as f32 / rows as f32)) as i32;
        for bx in 0..cols {
            let active = hash2(bx, by, seed) < block * 0.85;
            let (sx, sy) = if active {
                let dx = row_drift + ((hash2(bx, by, seed ^ 7) - 0.5) * 2.0 * shift as f32) as i32;
                let dy = ((hash2(bx, by, seed ^ 19) - 0.5) * 2.0 * (shift as f32 * 0.25)) as i32;
                (bx * bw + dx, by * bh + dy)
            } else {
                (bx * bw, by * bh)
            };
            for yy in 0..bh {
                for xx in 0..bw {
                    let dx = bx * bw + xx;
                    let dy = by * bh + yy;
                    if dx < w && dy < h {
                        let c = src.get_clamped(sx + xx, sy + yy);
                        out.set(dx, dy, c);
                    }
                }
            }
        }
    }
    out
}

pub fn lofi(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let bs = (st.f32("blockSize") * ctx.scale()).max(2.0) as i32;
    let levels = st.i32("levels").clamp(2, 64) as f32;
    let sat = 1.0 + st.f32("intensity") / 100.0 * 0.6;
    let noise = st.f32("noiseAmount") / 100.0 * 26.0;
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    for y in 0..h {
        for x in 0..w {
            let c = average_rect(
                src,
                x / bs * bs,
                y / bs * bs,
                x / bs * bs + bs,
                y / bs * bs + bs,
            );
            let l = luma(c);
            let mut col = [0f32; 3];
            for k in 0..3 {
                let v = l + (c[k] as f32 - l) * sat;
                let q = ((v / 255.0 * (levels - 1.0)).round() / (levels - 1.0)) * 255.0;
                col[k] = q + (hash2(x, y, 29) - 0.5) * noise;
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

pub fn rgb_split(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let dx = (st.f32("rgbShift") * ctx.scale()).round() as i32;
    let ang = st.f32("angle").to_radians();
    let (ox, oy) = (
        (dx as f32 * ang.cos()).round() as i32,
        (dx as f32 * ang.sin()).round() as i32,
    );
    for y in 0..h {
        for x in 0..w {
            let r = src.get_clamped(x + ox, y + oy);
            let g = src.get_u(x, y);
            let b = src.get_clamped(x - ox, y - oy);
            out.set(x, y, [r[0], g[1], b[2], 255]);
        }
    }
    out
}

pub fn scanline(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    let intensity = st.f32("scanlineIntensity") / 100.0;
    let density = (st.f32("scanlineDensity") / 240.0).max(0.25) * (h as f32 / 270.0).max(0.5);
    let noise = st.f32("noiseAmount") / 100.0;
    let flick = 1.0 + ((ctx.frame as f32) * 0.7).sin() * 0.04 * (st.f32("animSpeed") / 100.0);
    for y in 0..h {
        let line = (y as f32 * density * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        let f = (1.0 - intensity * 0.75 * line) * flick;
        for x in 0..w {
            let c = src.get_u(x, y);
            let n = (hash2(x, y, 13) - 0.5) * noise * 40.0;
            out.set(
                x,
                y,
                [
                    (c[0] as f32 * f + n).clamp(0.0, 255.0) as u8,
                    (c[1] as f32 * f + n).clamp(0.0, 255.0) as u8,
                    (c[2] as f32 * f + n).clamp(0.0, 255.0) as u8,
                    255,
                ],
            );
        }
    }
    out
}

pub fn thermal(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let temp = st.f32("temperature") / 100.0;
    let hot = st.f32("intensity") / 100.0;
    let blur = glyph_effects::blurs::fast_blur(src, 1.2);
    let ramp: [[u8; 3]; 6] = [
        [4, 2, 14],
        [40, 10, 110],
        [160, 20, 130],
        [255, 60, 40],
        [255, 180, 40],
        [255, 252, 220],
    ];
    for y in 0..h {
        for x in 0..w {
            let l = luma(blur.get_u(x, y));
            let t = (l * (0.75 + temp * 0.7) - (1.0 - hot) * 0.15 + temp * 0.08).clamp(0.0, 1.0);
            let col = sample_gradient(&ramp, t);
            let n = (hash2(x, y, 3) - 0.5) * 8.0;
            out.set(
                x,
                y,
                [
                    (col[0] as f32 + n).clamp(0.0, 255.0) as u8,
                    (col[1] as f32 + n).clamp(0.0, 255.0) as u8,
                    (col[2] as f32 + n).clamp(0.0, 255.0) as u8,
                    255,
                ],
            );
        }
    }
    let _ = ctx;
    out
}

pub fn beacon(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let (w, h) = (ctx.w, ctx.h);
    let mut out = src.clone();
    let sweep = st.f32("sweep").to_radians();
    let ang = sweep + ctx.t() * ctx.phase(st.f32("animSpeed")) * 2.5;
    let intensity = st.f32("intensity") / 100.0;
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    // Everything outside a narrow beam is dimmed; the beam itself is lifted.
    for y in 0..h {
        for x in 0..w {
            let a = (y as f32 - cy).atan2(x as f32 - cx);
            let mut d = (a - ang).sin().atan2((a - ang).cos()).abs(); // wrapped angular distance to beam
            let beams = st.i32("beams").max(1) as f32;
            let sector = std::f32::consts::TAU / beams;
            d = d.rem_euclid(sector);
            let d = d.min(sector - d) / sector; // 0 on a beam, 0.5 between
            let half = (0.10 + 0.08 * intensity).min(0.45);
            let lit = (1.0 - (d / half).powi(2)).clamp(0.0, 1.0);
            let c = src.get_u(x, y);
            let dim = 0.28 + 0.10 * (st.f32("sparkle") / 100.0);
            let mut col = [0f32; 3];
            for k in 0..3 {
                col[k] =
                    c[k] as f32 * (dim + 0.72 * lit * intensity) + 255.0 * lit * intensity * 0.22;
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
            let _ = sample_shift;
        }
    }
    // Bright core at the lamp.
    fill_circle(
        &mut out,
        cx,
        cy,
        (6.0 + 10.0 * intensity) * ctx.scale(),
        [255, 250, 230, 255],
    );
    fill_circle(
        &mut out,
        cx,
        cy,
        (14.0 + 20.0 * intensity) * ctx.scale(),
        [255, 240, 200, 70],
    );
    out
}

#[allow(dead_code)]
fn _ch_unused(c: [u8; 4]) -> f32 {
    ch(c, 0)
}
