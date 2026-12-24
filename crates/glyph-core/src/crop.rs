//! Source crop, rotation and flip, stored as fractions so it survives rescaling.

use crate::Bitmap;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Crop {
    /// Fractions of the source dimensions (0..1), stored so the crop survives
    /// rescaling.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rotation: i32,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            rotation: 0,
            flip_h: false,
            flip_v: false,
        }
    }
}

impl Crop {
    pub fn is_identity(&self) -> bool {
        (self.x).abs() < 1e-6
            && (self.y).abs() < 1e-6
            && (self.w - 1.0).abs() < 1e-6
            && (self.h - 1.0).abs() < 1e-6
            && self.rotation == 0
            && !self.flip_h
            && !self.flip_v
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.x < 0.0
            || self.y < 0.0
            || self.w <= 0.0
            || self.h <= 0.0
            || self.x + self.w > 1.0001
            || self.y + self.h > 1.0001
        {
            return Err("crop rectangle must lie inside the source (fractions 0..1)".into());
        }
        if ![0, 90, 180, 270].contains(&self.rotation) {
            return Err("rotation must be 0, 90, 180 or 270".into());
        }
        Ok(())
    }

    /// Pixel rectangle `(x, y, width, height)` selected by the fractions.
    /// Degenerate rectangles are clamped to at least one pixel inside the source.
    pub fn region(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        if width == 0 || height == 0 {
            return (0, 0, width, height);
        }
        let span = |start: f32, len: f32, limit: u32| -> (u32, u32) {
            let lim = limit as f32;
            let a = (start.clamp(0.0, 1.0) * lim).round() as i64;
            let b = ((start + len).clamp(0.0, 1.0) * lim).round() as i64;
            let a = a.clamp(0, limit as i64 - 1);
            let b = b.clamp(a + 1, limit as i64);
            (a as u32, (b - a) as u32)
        };
        let (x, w) = span(self.x, self.w, width);
        let (y, h) = span(self.y, self.h, height);
        (x, y, w, h)
    }

    /// Apply crop, then clockwise rotation, then horizontal and vertical flip.
    pub fn apply(&self, src: &Bitmap) -> Bitmap {
        if self.is_identity() || src.width == 0 || src.height == 0 {
            return src.clone();
        }
        let (x, y, w, h) = self.region(src.width, src.height);
        let mut out = src.crop(x as i32, y as i32, w, h);
        out = match self.rotation.rem_euclid(360) {
            90 => out.rotate90(),
            180 => out.rotate180(),
            270 => out.rotate270(),
            _ => out,
        };
        if self.flip_h {
            out = out.flip_horizontal();
        }
        if self.flip_v {
            out = out.flip_vertical();
        }
        out
    }
}
