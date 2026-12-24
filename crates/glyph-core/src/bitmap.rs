//! RGBA8 CPU bitmap used by the reference renderer, the effects and export.

use crate::color::{blend_over, clamp_u8, luma};

pub type Rgba = [u8; 4];

/// Pixel coordinate conversion accepting signed or unsigned indices.
pub trait Idx {
    fn idx(self) -> u32;
}
impl Idx for u32 {
    #[inline]
    fn idx(self) -> u32 {
        self
    }
}
impl Idx for i32 {
    #[inline]
    fn idx(self) -> u32 {
        self.max(0) as u32
    }
}
impl Idx for usize {
    #[inline]
    fn idx(self) -> u32 {
        self as u32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Bitmap {
    pub fn new<W: Idx, H: Idx>(width: W, height: H, fill: Rgba) -> Self {
        let (width, height) = (width.idx(), height.idx());
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..(width as usize * height as usize) {
            data.extend_from_slice(&fill);
        }
        Self {
            width,
            height,
            data,
        }
    }

    pub fn from_rgba(width: u32, height: u32, data: Vec<u8>) -> Self {
        assert_eq!(
            data.len(),
            width as usize * height as usize * 4,
            "bitmap buffer size mismatch"
        );
        Self {
            width,
            height,
            data,
        }
    }

    #[inline]
    pub fn index<X: Idx, Y: Idx>(&self, x: X, y: Y) -> usize {
        let (x, y) = (x.idx(), y.idx());
        (y as usize * self.width as usize + x as usize) * 4
    }

    /// Pixel by coordinates; out-of-range reads return transparent black.
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Rgba {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return [0, 0, 0, 0];
        }
        self.get_u(x as u32, y as u32)
    }

    #[inline]
    pub fn get_u<X: Idx, Y: Idx>(&self, x: X, y: Y) -> Rgba {
        let i = self.index(x, y);
        [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ]
    }

    /// Edge-clamped read (never returns transparent outside the frame).
    #[inline]
    pub fn get_clamped(&self, x: i32, y: i32) -> Rgba {
        let x = x.clamp(0, self.width as i32 - 1) as u32;
        let y = y.clamp(0, self.height as i32 - 1) as u32;
        self.get_u(x, y)
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: Rgba) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let i = self.index(x as u32, y as u32);
        self.data[i] = c[0];
        self.data[i + 1] = c[1];
        self.data[i + 2] = c[2];
        self.data[i + 3] = c[3];
    }

    /// Source-over blend of a straight-alpha colour at (x, y).
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Rgba) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let i = self.index(x as u32, y as u32);
        let d = [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ];
        let o = blend_over(d, c);
        self.data[i] = o[0];
        self.data[i + 1] = o[1];
        self.data[i + 2] = o[2];
        self.data[i + 3] = o[3];
    }

    /// Source-over blend with an extra coverage multiplier (0..1).
    #[inline]
    pub fn blend_coverage(&mut self, x: i32, y: i32, c: Rgba, coverage: f32) {
        if coverage <= 0.0 {
            return;
        }
        let a = (c[3] as f32 * coverage.clamp(0.0, 1.0)) as u8;
        self.blend(x, y, [c[0], c[1], c[2], a]);
    }

    #[inline]
    pub fn luma_at(&self, x: u32, y: u32) -> f32 {
        luma(self.get_u(x, y))
    }

    pub fn fill(&mut self, c: Rgba) {
        for px in self.data.chunks_exact_mut(4) {
            px.copy_from_slice(&c);
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.set(xx, yy, c);
            }
        }
    }

    pub fn blended_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.blend(xx, yy, c);
            }
        }
    }

    /// Bilinear sample at continuous pixel coordinates (pixel centres at +0.5).
    pub fn sample_bilinear(&self, fx: f32, fy: f32) -> Rgba {
        if self.width == 0 || self.height == 0 {
            return [0, 0, 0, 0];
        }
        let x = fx - 0.5;
        let y = fy - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let tx = x - x0;
        let ty = y - y0;
        let xi = x0 as i32;
        let yi = y0 as i32;
        let c00 = self.get_clamped(xi, yi);
        let c10 = self.get_clamped(xi + 1, yi);
        let c01 = self.get_clamped(xi, yi + 1);
        let c11 = self.get_clamped(xi + 1, yi + 1);
        let mut out = [0u8; 4];
        for k in 0..4 {
            let top = c00[k] as f32 * (1.0 - tx) + c10[k] as f32 * tx;
            let bot = c01[k] as f32 * (1.0 - tx) + c11[k] as f32 * tx;
            // Premultiply alpha for correct edges.
            out[k] = clamp_u8(top * (1.0 - ty) + bot * ty);
        }
        out
    }

    /// Nearest-neighbour sample, edge clamped.
    pub fn sample_nearest(&self, fx: f32, fy: f32) -> Rgba {
        if self.width == 0 || self.height == 0 {
            return [0, 0, 0, 0];
        }
        let x = fx.floor() as i32;
        let y = fy.floor() as i32;
        self.get_clamped(x, y)
    }

    /// Bilinear sample returning transparent black outside the frame (for warps).
    pub fn sample_bilinear_inside(&self, fx: f32, fy: f32) -> Rgba {
        if fx < 0.0 || fy < 0.0 || fx >= self.width as f32 || fy >= self.height as f32 {
            return [0, 0, 0, 0];
        }
        self.sample_bilinear(fx, fy)
    }

    pub fn crop(&self, x: i32, y: i32, w: u32, h: u32) -> Bitmap {
        let mut out = Bitmap::new(w, h, [0, 0, 0, 0]);
        for yy in 0..h as i32 {
            for xx in 0..w as i32 {
                out.set(xx, yy, self.get_clamped(x + xx, y + yy));
            }
        }
        out
    }

    /// 90 degrees clockwise.
    pub fn rotate90(&self) -> Bitmap {
        let mut out = Bitmap::new(self.height, self.width, [0, 0, 0, 0]);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set(
                    self.height as i32 - 1 - y as i32,
                    x as i32,
                    self.get_u(x, y),
                );
            }
        }
        out
    }

    pub fn rotate180(&self) -> Bitmap {
        self.rotate90().rotate90()
    }

    pub fn rotate270(&self) -> Bitmap {
        self.rotate90().rotate90().rotate90()
    }

    pub fn flip_horizontal(&self) -> Bitmap {
        let mut out = Bitmap::new(self.width, self.height, [0, 0, 0, 0]);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set(self.width as i32 - 1 - x as i32, y as i32, self.get_u(x, y));
            }
        }
        out
    }

    pub fn flip_vertical(&self) -> Bitmap {
        let mut out = Bitmap::new(self.width, self.height, [0, 0, 0, 0]);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set(
                    x as i32,
                    self.height as i32 - 1 - y as i32,
                    self.get_u(x, y),
                );
            }
        }
        out
    }

    pub fn scale_nearest(&self, nw: u32, nh: u32) -> Bitmap {
        let mut out = Bitmap::new(nw, nh, [0, 0, 0, 0]);
        if self.width == 0 || self.height == 0 || nw == 0 || nh == 0 {
            return out;
        }
        let sx = self.width as f32 / nw as f32;
        let sy = self.height as f32 / nh as f32;
        for y in 0..nh {
            for x in 0..nw {
                out.set(
                    x as i32,
                    y as i32,
                    self.get_clamped(
                        ((x as f32 + 0.5) * sx - 0.5).round() as i32,
                        ((y as f32 + 0.5) * sy - 0.5).round() as i32,
                    ),
                );
            }
        }
        out
    }

    pub fn scale_bilinear(&self, nw: u32, nh: u32) -> Bitmap {
        let mut out = Bitmap::new(nw, nh, [0, 0, 0, 0]);
        if self.width == 0 || self.height == 0 || nw == 0 || nh == 0 {
            return out;
        }
        let sx = self.width as f32 / nw as f32;
        let sy = self.height as f32 / nh as f32;
        for y in 0..nh {
            for x in 0..nw {
                let fx = (x as f32 + 0.5) * sx - 0.5 + 0.5;
                let fy = (y as f32 + 0.5) * sy - 0.5 + 0.5;
                out.set(x as i32, y as i32, self.sample_bilinear(fx, fy));
            }
        }
        out
    }

    /// Draw `src` over `self` at (dx, dy), clipping at the edges.
    pub fn blit(&mut self, src: &Bitmap, dx: i32, dy: i32) {
        for y in 0..src.height as i32 {
            let ty = dy + y;
            if ty < 0 || ty >= self.height as i32 {
                continue;
            }
            for x in 0..src.width as i32 {
                let tx = dx + x;
                if tx < 0 || tx >= self.width as i32 {
                    continue;
                }
                let c = src.get_u(x as u32, y as u32);
                if c[3] == 255 {
                    self.set(tx, ty, c);
                } else if c[3] > 0 {
                    self.blend(tx, ty, c);
                }
            }
        }
    }

    /// Convert to raw RGB bytes (alpha dropped), the input of JPEG/MP4 encoders.
    pub fn to_rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize * 3);
        for px in self.data.chunks_exact(4) {
            out.extend_from_slice(&px[0..3]);
        }
        out
    }

    /// Fill transparent areas with a colour.
    pub fn flatten_on(&self, bg: Rgba) -> Bitmap {
        let mut out = self.clone();
        for px in out.data.chunks_exact_mut(4) {
            if px[3] < 255 {
                let a = px[3] as f32 / 255.0;
                px[0] = clamp_u8(px[0] as f32 * a + bg[0] as f32 * (1.0 - a));
                px[1] = clamp_u8(px[1] as f32 * a + bg[1] as f32 * (1.0 - a));
                px[2] = clamp_u8(px[2] as f32 * a + bg[2] as f32 * (1.0 - a));
                px[3] = 255;
            }
        }
        out
    }

    /// Whether every pixel is fully opaque.
    pub fn is_opaque(&self) -> bool {
        self.data.chunks_exact(4).all(|p| p[3] == 255)
    }
}
