//! Shared rasterisation, noise, sampling and geometric helpers for the
//! reference CPU renderer.

pub use glyph_core::color::{clamp01, clamp_u8, lerp_rgb, luma};
pub use glyph_core::palettes::{nearest_color, palette_by_id, sample_gradient};
use glyph_core::{Bitmap, RenderMode, State};
use std::sync::OnceLock;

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

/// Deterministic RNG (xorshift32) for seeded layout decisions.
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x9e37_79b9 } else { seed })
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    #[inline]
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() & 0x00ff_ffff) as f32 / 16_777_216.0
    }
    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    #[inline]
    pub fn usize(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u32() as usize) % n
        }
    }
}

/// Smooth value noise in 0..1.
pub fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - x.floor();
    let yf = y - y.floor();
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi, seed);
    let b = hash2(xi + 1, yi, seed);
    let c = hash2(xi, yi + 1, seed);
    let d = hash2(xi + 1, yi + 1, seed);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    top + (bot - top) * v
}

/// Fractal Brownian motion in 0..1.
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += value_noise(x * freq, y * freq, seed.wrapping_add(o * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.0
    }
}

/// 64×64 blue-noise threshold matrix (void-and-cluster style, generated once).
pub fn blue_noise() -> &'static [f32] {
    static BN: OnceLock<Vec<f32>> = OnceLock::new();
    BN.get_or_init(|| {
        const N: usize = 64;
        let mut rng = Rng::new(0x51ed_270b);
        // Blue-noise-like energy minimisation using iterative toroidal relaxation.
        let mut pts: Vec<(f32, f32)> = (0..N * N)
            .map(|_| (rng.f32() * N as f32, rng.f32() * N as f32))
            .collect();
        for _ in 0..3 {
            let mut acc = vec![(0f32, 0f32); N * N];
            let mut cnt = vec![0u32; N * N];
            for &(px, py) in &pts {
                let cell = ((py as usize) % N) * N + ((px as usize) % N);
                acc[cell].0 += px;
                acc[cell].1 += py;
                cnt[cell] += 1;
            }
            for p in pts.iter_mut() {
                let cx = (p.0 as usize) % N;
                let cy = (p.1 as usize) % N;
                let mut sx = 0.0;
                let mut sy = 0.0;
                let mut wsum = 0.0;
                for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let nx = (cx as i32 + dx).rem_euclid(N as i32) as usize;
                        let ny = (cy as i32 + dy).rem_euclid(N as i32) as usize;
                        let c = cnt[ny * N + nx] as f32;
                        if c > 0.0 {
                            let w = c * c;
                            sx += acc[ny * N + nx].0 / c * w;
                            sy += acc[ny * N + nx].1 / c * w;
                            wsum += w;
                        }
                    }
                }
                if wsum > 0.0 {
                    p.0 = (sx / wsum) + (p.0 - p.0.floor() - 0.5) * 0.15;
                    p.1 = (sy / wsum) + (p.1 - p.1.floor() - 0.5) * 0.15;
                }
            }
        }
        // Rank the visited cells into thresholds.
        let mut thresh = vec![f32::MAX; N * N];
        for &(px, py) in &pts {
            let x = (px.floor() as i32).rem_euclid(N as i32) as usize;
            let y = (py.floor() as i32).rem_euclid(N as i32) as usize;
            thresh[y * N + x] = hash2(x as i32, y as i32, 77);
        }
        // Fill any unvisited cells by neighbour average so no cell stays at max.
        for y in 0..N {
            for x in 0..N {
                if thresh[y * N + x] == f32::MAX {
                    let l = thresh[y * N + (x + N - 1) % N];
                    let t = thresh[(y + N - 1) % N * N + x];
                    let v = [l, t]
                        .iter()
                        .filter(|v| **v != f32::MAX)
                        .copied()
                        .sum::<f32>();
                    thresh[y * N + x] = (v * 0.5 + 0.01).min(0.999);
                }
            }
        }
        // Normalise to ranks so the matrix has a uniform histogram.
        let mut order: Vec<usize> = (0..N * N).collect();
        order.sort_by(|a, b| {
            thresh[*a]
                .partial_cmp(&thresh[*b])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut out = vec![0f32; N * N];
        for (rank, idx) in order.into_iter().enumerate() {
            out[idx] = (rank as f32 + 0.5) / (N * N) as f32;
        }
        out
    })
}

#[inline]
pub fn blue_noise_at(x: i32, y: i32) -> f32 {
    let bn = blue_noise();
    bn[((y.rem_euclid(64)) * 64 + (x.rem_euclid(64))) as usize]
}

// ---------------------------------------------------------------------------
// Sampling and colour resolution
// ---------------------------------------------------------------------------

/// Bilinear sample from normalised coordinates (0..1 maps across the frame).
#[inline]
pub fn sample_uv(src: &Bitmap, u: f32, v: f32) -> [u8; 4] {
    src.sample_bilinear(u * src.width as f32, v * src.height as f32)
}

/// Average colour of a source rectangle (clamped).
pub fn average_rect(src: &Bitmap, x0: i32, y0: i32, x1: i32, y1: i32) -> [u8; 4] {
    let xa = x0.clamp(0, src.width as i32);
    let ya = y0.clamp(0, src.height as i32);
    let xb = x1.clamp(0, src.width as i32);
    let yb = y1.clamp(0, src.height as i32);
    if xb <= xa || yb <= ya {
        return [0, 0, 0, 255];
    }
    const TARGET_SAMPLES: u64 = 400;
    let mut acc = [0u64; 4];
    let mut n = 0u64;
    let area = ((xb - xa) as u64) * ((yb - ya) as u64);
    let step = (area / TARGET_SAMPLES).max(1);
    let mut k = 0u64;
    for y in ya..yb {
        for x in xa..xb {
            k += 1;
            if k % step != 0 {
                continue;
            }
            let c = src.get_u(x as u32, y as u32);
            for ch in 0..4 {
                acc[ch] += c[ch] as u64;
            }
            n += 1;
        }
    }
    if n == 0 {
        return [0, 0, 0, 255];
    }
    [
        (acc[0] / n) as u8,
        (acc[1] / n) as u8,
        (acc[2] / n) as u8,
        (acc[3] / n) as u8,
    ]
}

/// Apply the state's colour handling (colorMode / palette / duotone) to a
/// sampled source colour.
pub fn paint_color(st: &State, sample: [u8; 4], override_mono: Option<[u8; 4]>) -> [u8; 4] {
    let _a = sample[3];
    match st.str("colorMode") {
        "mono" => override_mono.unwrap_or_else(|| st.color("fgColor")),
        "palette" => {
            let id = st.str("palette");
            match palette_by_id(id) {
                Some(p) if !p.colors.is_empty() => {
                    let c = nearest_color(p.colors, [sample[0], sample[1], sample[2]]);
                    [c[0], c[1], c[2], 255]
                }
                _ => sample,
            }
        }
        "duotone" => {
            let a_c = st.color("targetColorA");
            let b_c = st.color("targetColorB");
            let t = luma(sample).powf(st.f32("gamma").max(0.1));
            lerp_rgb(a_c, b_c, t)
        }
        _ => sample,
    }
}

/// A palette for art-directed modes (print/tile styles) from the `palette`
/// parameter, falling back to the provided default stops.
pub fn style_palette(st: &State, fallback: &'static [[u8; 3]]) -> &'static [[u8; 3]] {
    match palette_by_id(st.str("palette")) {
        Some(p) => p.colors,
        None => fallback,
    }
}

pub fn gradient_at(st: &State, fallback: &'static [[u8; 3]], t: f32) -> [u8; 4] {
    let c = sample_gradient(style_palette(st, fallback), t);
    [c[0], c[1], c[2], 255]
}

/// Distance between two colours (0..1) for palette-style tests.
#[inline]
pub fn color_dist(a: [u8; 4], b: [u8; 4]) -> f32 {
    ((a[0] as f32 - b[0] as f32).powi(2)
        + (a[1] as f32 - b[1] as f32).powi(2)
        + (a[2] as f32 - b[2] as f32).powi(2))
    .sqrt()
        / 441.67
}

pub fn is_mono_mode(st: &State) -> bool {
    st.str("colorMode") == "mono"
}

// ---------------------------------------------------------------------------
// Drawing primitives (anti-aliased coverage blends)
// ---------------------------------------------------------------------------

#[inline]
pub fn fill_circle(dst: &mut Bitmap, cx: f32, cy: f32, r: f32, color: [u8; 4]) {
    if r <= 0.0 {
        return;
    }
    let x0 = (cx - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    for y in y0..=y1 {
        if y < 0 || y >= dst.height as i32 {
            continue;
        }
        for x in x0..=x1 {
            if x < 0 || x >= dst.width as i32 {
                continue;
            }
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = (r - d + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                dst.blend_coverage(x, y, color, cov);
            }
        }
    }
}

#[inline]
pub fn stroke_circle(dst: &mut Bitmap, cx: f32, cy: f32, r: f32, width: f32, color: [u8; 4]) {
    if r <= 0.0 || width <= 0.0 {
        return;
    }
    let hw = width * 0.5;
    let x0 = (cx - r - hw - 1.0).floor() as i32;
    let x1 = (cx + r + hw + 1.0).ceil() as i32;
    let y0 = (cy - r - hw - 1.0).floor() as i32;
    let y1 = (cy + r + hw + 1.0).ceil() as i32;
    for y in y0..=y1 {
        if y < 0 || y >= dst.height as i32 {
            continue;
        }
        for x in x0..=x1 {
            if x < 0 || x >= dst.width as i32 {
                continue;
            }
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = (hw - (d - r).abs() + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                dst.blend_coverage(x, y, color, cov);
            }
        }
    }
}

/// Filled rounded rectangle between (x0,y0) and (x1,y1) (exclusive corners of
/// the bounding box in pixel coordinates).
pub fn fill_round_rect(
    dst: &mut Bitmap,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    color: [u8; 4],
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let r = radius.clamp(0.0, (x1 - x0).min(y1 - y0) * 0.5);
    let ix0 = x0.floor() as i32;
    let iy0 = y0.floor() as i32;
    let ix1 = x1.ceil() as i32;
    let iy1 = y1.ceil() as i32;
    for y in iy0..iy1 {
        if y < 0 || y >= dst.height as i32 {
            continue;
        }
        for x in ix0..ix1 {
            if x < 0 || x >= dst.width as i32 {
                continue;
            }
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            // Signed distance to rounded box.
            let qx = ((px - (x0 + x1) * 0.5).abs() - ((x1 - x0) * 0.5 - r)).max(0.0);
            let qy = ((py - (y0 + y1) * 0.5).abs() - ((y1 - y0) * 0.5 - r)).max(0.0);
            let inside_box = px >= x0 - 0.5 && px <= x1 + 0.5 && py >= y0 - 0.5 && py <= y1 + 0.5;
            if !inside_box {
                continue;
            }
            let d = (qx * qx + qy * qy).sqrt() - r;
            let cov = (-d + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                dst.blend_coverage(x, y, color, cov);
            }
        }
    }
}

pub fn fill_ellipse(dst: &mut Bitmap, cx: f32, cy: f32, rx: f32, ry: f32, color: [u8; 4]) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let x0 = (cx - rx - 1.0).floor() as i32;
    let x1 = (cx + rx + 1.0).ceil() as i32;
    let y0 = (cy - ry - 1.0).floor() as i32;
    let y1 = (cy + ry + 1.0).ceil() as i32;
    for y in y0..=y1 {
        if y < 0 || y >= dst.height as i32 {
            continue;
        }
        for x in x0..=x1 {
            if x < 0 || x >= dst.width as i32 {
                continue;
            }
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            let cov = ((1.0 - d) * rx.min(ry) + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                dst.blend_coverage(x, y, color, cov);
            }
        }
    }
}

/// Anti-aliased line segment with a given width.
pub fn draw_line(dst: &mut Bitmap, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: [u8; 4]) {
    if width <= 0.0 {
        return;
    }
    let hw = width * 0.5;
    let bx0 = (x0.min(x1) - hw - 1.0).floor() as i32;
    let bx1 = (x0.max(x1) + hw + 1.0).ceil() as i32;
    let by0 = (y0.min(y1) - hw - 1.0).floor() as i32;
    let by1 = (y0.max(y1) + hw + 1.0).ceil() as i32;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len2 = (dx * dx + dy * dy).max(1e-6);
    for y in by0..=by1 {
        if y < 0 || y >= dst.height as i32 {
            continue;
        }
        for x in bx0..=bx1 {
            if x < 0 || x >= dst.width as i32 {
                continue;
            }
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
            let cx = x0 + dx * t;
            let cy = y0 + dy * t;
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cov = (hw - d + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                dst.blend_coverage(x, y, color, cov);
            }
        }
    }
}

/// Filled triangle (barycentric coverage).
pub fn fill_triangle(dst: &mut Bitmap, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], color: [u8; 4]) {
    let minx = p0[0].min(p1[0]).min(p2[0]).floor() as i32 - 1;
    let maxx = p0[0].max(p1[0]).max(p2[0]).ceil() as i32 + 1;
    let miny = p0[1].min(p1[1]).min(p2[1]).floor() as i32 - 1;
    let maxy = p0[1].max(p1[1]).max(p2[1]).ceil() as i32 + 1;
    let area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (p1[1] - p0[1]);
    if area.abs() < 1e-6 {
        return;
    }
    let sign = area.signum();
    let inv = 1.0 / area;
    let x0 = minx.max(0);
    let y0 = miny.max(0);
    let x1 = maxx.min(dst.width as i32 - 1);
    let y1 = maxy.min(dst.height as i32 - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let w0 = ((p1[0] - px) * (p2[1] - py) - (p2[0] - px) * (p1[1] - py)) * sign * inv;
            let w1 = ((p2[0] - px) * (p0[1] - py) - (p0[0] - px) * (p2[1] - py)) * sign * inv;
            let w2 = 1.0 - w0 - w1;
            let mn = w0.min(w1).min(w2);
            if mn > -0.02 {
                let cov = (mn * 12.0 + 0.5).clamp(0.0, 1.0);
                dst.blend_coverage(x, y, color, cov);
            }
        }
    }
}

/// Even-odd polygon fill with 2×2 supersampling.
pub fn fill_polygon(dst: &mut Bitmap, pts: &[[f32; 2]], color: [u8; 4]) {
    if pts.len() < 3 {
        return;
    }
    let minx = pts.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor() as i32;
    let maxx = pts.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() as i32;
    let miny = pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor() as i32;
    let maxy = pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as i32;
    let inside = |x: f32, y: f32| -> bool {
        let mut c = false;
        let n = pts.len();
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = (pts[i][0], pts[i][1]);
            let (xj, yj) = (pts[j][0], pts[j][1]);
            if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi + 1e-9) + xi) {
                c = !c;
            }
            j = i;
        }
        c
    };
    for y in miny.max(0)..maxy.min(dst.height as i32 - 1) {
        for x in minx.max(0)..maxx.min(dst.width as i32 - 1) {
            let hits = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                .iter()
                .filter(|(ox, oy)| inside(x as f32 + ox, y as f32 + oy))
                .count();
            if hits > 0 {
                dst.blend_coverage(x, y, color, hits as f32 / 4.0);
            }
        }
    }
}

/// Flat-top hexagon fill (cx, cy centre, r circumradius).
pub fn fill_hexagon(dst: &mut Bitmap, cx: f32, cy: f32, r: f32, color: [u8; 4]) {
    let pts: Vec<[f32; 2]> = (0..6)
        .map(|i| {
            let a = std::f32::consts::PI / 3.0 * i as f32;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect();
    fill_polygon(dst, &pts, color);
}

#[inline]
pub fn shade(c: [u8; 4], k: f32) -> [u8; 4] {
    [
        clamp_u8(c[0] as f32 * k),
        clamp_u8(c[1] as f32 * k),
        clamp_u8(c[2] as f32 * k),
        c[3],
    ]
}

#[inline]
pub fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    [
        clamp_u8(a[0] as f32 * inv + b[0] as f32 * t),
        clamp_u8(a[1] as f32 * inv + b[1] as f32 * t),
        clamp_u8(a[2] as f32 * inv + b[2] as f32 * t),
        clamp_u8(a[3] as f32 * inv + b[3] as f32 * t),
    ]
}

#[inline]
pub fn add_light(dst: &mut Bitmap, x: i32, y: i32, color: [u8; 4], amount: f32) {
    if x < 0 || y < 0 || x >= dst.width as i32 || y >= dst.height as i32 || amount <= 0.0 {
        return;
    }
    let i = dst.index(x as u32, y as u32);
    for ch in 0..3 {
        dst.data[i + ch] = clamp_u8(dst.data[i + ch] as f32 + color[ch] as f32 * amount);
    }
    dst.data[i + 3] = 255;
}

// ---------------------------------------------------------------------------
// Point sets: jittered grid, Voronoi and Delaunay
// ---------------------------------------------------------------------------

/// Jittered grid of points over a w×h frame. `jitter` is 0..1 of a cell.
pub fn jittered_points(w: f32, h: f32, cell: f32, jitter: f32, seed: u32) -> Vec<[f32; 2]> {
    let cols = (w / cell).ceil() as i32 + 1;
    let rows = (h / cell).ceil() as i32 + 1;
    let mut pts = Vec::new();
    for gy in 0..rows {
        for gx in 0..cols {
            let jx = (hash2(gx, gy, seed) - 0.5) * cell * jitter;
            let jy = (hash2(gx, gy, seed ^ 0x55) - 0.5) * cell * jitter;
            pts.push([(gx as f32 + 0.5) * cell + jx, (gy as f32 + 0.5) * cell + jy]);
        }
    }
    pts
}

/// Voronoi diagram over a jittered grid with O(1) nearest-site lookup.
pub struct Voronoi {
    pub sites: Vec<[f32; 2]>,
    pub cell: f32,
    cols: i32,
    rows: i32,
}

impl Voronoi {
    pub fn new(w: f32, h: f32, cell: f32, jitter: f32, seed: u32) -> Self {
        let cell = cell.max(2.0);
        let cols = (w / cell).ceil() as i32 + 2;
        let rows = (h / cell).ceil() as i32 + 2;
        let mut sites = Vec::with_capacity((cols * rows) as usize);
        for gy in -1..rows - 1 {
            for gx in -1..cols - 1 {
                let jx = (hash2(gx, gy, seed) - 0.5) * cell * jitter;
                let jy = (hash2(gx, gy, seed ^ 0x55) - 0.5) * cell * jitter;
                sites.push([(gx as f32 + 0.5) * cell + jx, (gy as f32 + 0.5) * cell + jy]);
            }
        }
        // Grid index mapping: index = (gy+1)*cols + (gx+1) for gy in -1..rows-1 → row = gy+1 in 0..rows
        Self {
            sites,
            cell,
            cols,
            rows,
        }
    }

    #[inline]
    fn site(&self, gx: i32, gy: i32) -> Option<[f32; 2]> {
        if gx < -1 || gy < -1 || gx >= self.cols - 1 || gy >= self.rows - 1 {
            return None;
        }
        let idx = ((gy + 1) * self.cols + (gx + 1)) as usize;
        self.sites.get(idx).copied()
    }

    /// Returns (site index, nearest distance, second nearest distance,
    /// vector to nearest site).
    pub fn query(&self, x: f32, y: f32) -> (usize, f32, f32, [f32; 2]) {
        let gx = (x / self.cell).floor() as i32;
        let gy = (y / self.cell).floor() as i32;
        let mut best = (usize::MAX, f32::MAX, 0.0, 0.0);
        let mut second = f32::MAX;
        let mut best_site = [0.0, 0.0];
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (sx, sy) = (gx + dx, gy + dy);
                if let Some(p) = self.site(sx, sy) {
                    let d = ((x - p[0]).powi(2) + (y - p[1]).powi(2)).sqrt();
                    if d < best.1 {
                        second = best.1;
                        best = (((sy + 1) * self.cols + (sx + 1)) as usize, d, 0.0, 0.0);
                        best_site = p;
                    } else if d < second {
                        second = d;
                    }
                }
            }
        }
        let _ = best_site;
        (best.0, best.1, second, [best_site[0] - x, best_site[1] - y])
    }

    /// Distance to the nearest cell border (approximate via d2-d1)/2.
    #[inline]
    pub fn border_distance(&self, x: f32, y: f32) -> f32 {
        let (_i, d1, d2, _v) = self.query(x, y);
        (d2 - d1) * 0.5
    }
}

/// Bowyer–Watson Delaunay triangulation. Returns triangles as index triples.
pub fn delaunay(points: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    let mut minx = f32::MAX;
    let mut miny = f32::MAX;
    let mut maxx = f32::MIN;
    let mut maxy = f32::MIN;
    for p in points {
        minx = minx.min(p[0]);
        miny = miny.min(p[1]);
        maxx = maxx.max(p[0]);
        maxy = maxy.max(p[1]);
    }
    let dx = maxx - minx;
    let dy = maxy - miny;
    let dmax = dx.max(dy).max(1.0);
    let midx = (minx + maxx) * 0.5;
    let midy = (miny + maxy) * 0.5;
    // Super-triangle vertices appended at n, n+1, n+2.
    let mut pts: Vec<[f32; 2]> = points.to_vec();
    pts.push([midx - 20.0 * dmax, midy - dmax]);
    pts.push([midx + 20.0 * dmax, midy - dmax]);
    pts.push([midx, midy + 20.0 * dmax]);
    let circumcircle = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| -> ([f32; 2], f32) {
        let ax = a[0];
        let ay = a[1];
        let bx = b[0];
        let by = b[1];
        let cx = c[0];
        let cy = c[1];
        let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
        if d.abs() < 1e-9 {
            return ([0.0, 0.0], f32::INFINITY);
        }
        let a2 = ax * ax + ay * ay;
        let b2 = bx * bx + by * by;
        let c2 = cx * cx + cy * cy;
        let ux = (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / d;
        let uy = (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / d;
        ([ux, uy], (ax - ux).powi(2) + (ay - uy).powi(2))
    };
    let mut tris: Vec<[usize; 3]> = vec![[n, n + 1, n + 2]];
    for i in 0..n {
        let p = pts[i];
        let mut bad: Vec<[usize; 3]> = Vec::new();
        let mut keep: Vec<[usize; 3]> = Vec::new();
        for t in &tris {
            let (c, r2) = circumcircle(pts[t[0]], pts[t[1]], pts[t[2]]);
            let d2 = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2);
            if d2 <= r2 + 1e-6 {
                bad.push(*t);
            } else {
                keep.push(*t);
            }
        }
        // Polygonal hole boundary: edges that appear only once among bad tris.
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for t in &bad {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if let Some(pos) = edges
                    .iter()
                    .position(|&(x, y)| (x == b && y == a) || (x == a && y == b))
                {
                    edges.swap_remove(pos);
                } else {
                    edges.push((a, b));
                }
            }
        }
        for (a, b) in edges {
            keep.push([a, b, i]);
        }
        tris = keep;
    }
    tris.retain(|t| t[0] < n && t[1] < n && t[2] < n);
    tris
}

/// Resolve the effective mode for a state (used by dispatch).
pub fn mode_label(m: RenderMode) -> &'static str {
    m.name()
}
