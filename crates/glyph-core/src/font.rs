//! Glyph rasterisation for the CPU renderer and the ASCII post effect.
//!
//! Uses the embedded DejaVu Sans Mono (Bitstream Vera / DejaVu licence, see
//! assets/fonts/DejaVu-LICENSE.txt) through `fontdue`. Rasterised glyphs are
//! cached by (character, quantised pixel size).

use crate::bitmap::Bitmap;
use crate::color::{clamp01, clamp_u8};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub const EMBEDDED_FONT: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSansMono.ttf");
pub const EMBEDDED_FONT_BOLD: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans-Bold.ttf");

#[derive(Clone, Debug)]
pub struct GlyphBitmap {
    pub width: usize,
    pub height: usize,
    /// Horizontal offset from the pen origin to the bitmap's left edge.
    pub left: f32,
    /// Distance from the baseline up to the bitmap's top edge.
    pub top: f32,
    pub advance: f32,
    pub alpha: Vec<u8>,
}

impl GlyphBitmap {
    pub fn blank() -> Self {
        Self {
            width: 0,
            height: 0,
            left: 0.0,
            top: 0.0,
            advance: 0.0,
            alpha: Vec::new(),
        }
    }
}

pub struct GlyphAtlas {
    font: Font,
    cache: Mutex<HashMap<(char, u32), GlyphBitmap>>,
}

impl GlyphAtlas {
    fn from_bytes(bytes: &[u8]) -> Self {
        let font =
            Font::from_bytes(bytes, FontSettings::default()).expect("embedded font is valid");
        Self {
            font,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Shared regular-weight atlas.
    pub fn shared() -> &'static GlyphAtlas {
        static ATLAS: OnceLock<GlyphAtlas> = OnceLock::new();
        ATLAS.get_or_init(|| GlyphAtlas::from_bytes(EMBEDDED_FONT))
    }

    /// Shared bold-weight atlas (used for headings on the text layer and stamps).
    pub fn shared_bold() -> &'static GlyphAtlas {
        static ATLAS: OnceLock<GlyphAtlas> = OnceLock::new();
        ATLAS.get_or_init(|| GlyphAtlas::from_bytes(EMBEDDED_FONT_BOLD))
    }

    /// Size quantisation key (quarter pixels).
    fn size_key(px: f32) -> u32 {
        ((px.clamp(1.0, 512.0)) * 4.0).round() as u32
    }

    pub fn glyph_metrics(&self, ch: char, px: f32) -> fontdue::Metrics {
        self.font.metrics(ch, (Self::size_key(px) as f32) / 4.0)
    }

    pub fn has_glyph(&self, ch: char) -> bool {
        self.font.lookup_glyph_index(ch) != 0
    }

    /// Rasterised coverage bitmap for `ch` at roughly `px` pixels.
    pub fn glyph(&self, ch: char, px: f32) -> GlyphBitmap {
        let key = (ch, Self::size_key(px));
        if let Ok(cache) = self.cache.lock() {
            if let Some(g) = cache.get(&key) {
                return g.clone();
            }
        }
        let size = (key.1 as f32) / 4.0;
        let (metrics, alpha) = self.font.rasterize(ch, size);
        let g = GlyphBitmap {
            width: metrics.width,
            height: metrics.height,
            left: metrics.xmin as f32,
            top: metrics.ymin as f32 + metrics.height as f32,
            advance: metrics.advance_width,
            alpha,
        };
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, g.clone());
        }
        g
    }

    /// Advance width of one character at `px`.
    pub fn advance(&self, ch: char, px: f32) -> f32 {
        self.glyph(ch, px).advance
    }

    /// Measure a string at `px` (sum of advances).
    pub fn measure(&self, text: &str, px: f32) -> f32 {
        text.chars().map(|c| self.glyph(c, px).advance).sum()
    }

    /// Draw a glyph with its pen origin (baseline-left) at (pen_x, baseline_y).
    pub fn draw_pen(
        &self,
        dst: &mut Bitmap,
        ch: char,
        pen_x: f32,
        baseline_y: f32,
        px: f32,
        color: [u8; 4],
    ) {
        let g = self.glyph(ch, px);
        if g.width == 0 || g.height == 0 {
            return;
        }
        let ox = pen_x + g.left;
        let oy = baseline_y - g.top;
        let x0 = ox.floor() as i32;
        let y0 = oy.floor() as i32;
        let fx = ox - ox.floor();
        let fy = oy - oy.floor();
        let gw = g.width as i32;
        let gh = g.height as i32;
        let a_mul = color[3] as f32 / 255.0;
        for gy in 0..gh {
            let dy = y0 + gy;
            if dy < 0 || dy >= dst.height as i32 {
                continue;
            }
            for gx in 0..gw {
                let dx = x0 + gx;
                if dx < 0 || dx >= dst.width as i32 {
                    continue;
                }
                let a = g.alpha[(gy * gw + gx) as usize] as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                dst.blend_coverage(
                    dx,
                    dy,
                    [color[0], color[1], color[2], 255],
                    clamp01(a * a_mul),
                );
                // Sub-pixel spill keeps small text smooth instead of stair-stepped.
                if fx > 0.25 {
                    dst.blend_coverage(
                        dx + 1,
                        dy,
                        [color[0], color[1], color[2], 255],
                        a * fx * a_mul * 0.8,
                    );
                }
                if fy > 0.25 && gy == gh - 1 {
                    dst.blend_coverage(
                        dx,
                        dy + 1,
                        [color[0], color[1], color[2], 255],
                        a * fy * a_mul * 0.6,
                    );
                }
            }
        }
    }

    /// Draw one glyph centred inside a cell, scaled to fit `px` (never clipped
    /// beyond the cell on the bottom edge unless the glyph is taller than it).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_cell(
        &self,
        dst: &mut Bitmap,
        ch: char,
        cell_x: f32,
        cell_y: f32,
        cell_w: f32,
        cell_h: f32,
        px: f32,
        color: [u8; 4],
    ) {
        let g = self.glyph(ch, px);
        let pen_x = cell_x + (cell_w - g.advance) * 0.5;
        let baseline = cell_y + (cell_h + px * 0.72) * 0.5;
        self.draw_pen(dst, ch, pen_x, baseline, px, color);
    }

    /// Draw a string on one baseline starting at (x, baseline_y).
    pub fn draw_text(
        &self,
        dst: &mut Bitmap,
        text: &str,
        x: f32,
        baseline_y: f32,
        px: f32,
        color: [u8; 4],
    ) {
        let mut pen = x;
        for ch in text.chars() {
            let g = self.glyph(ch, px);
            self.draw_pen(dst, ch, pen, baseline_y, px, color);
            pen += g.advance;
        }
    }

    /// Draw text with a dark drop shadow (text layer).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_shadow(
        &self,
        dst: &mut Bitmap,
        text: &str,
        x: f32,
        baseline_y: f32,
        px: f32,
        color: [u8; 4],
        shadow: [u8; 4],
        offset: f32,
    ) {
        self.draw_text(dst, text, x + offset, baseline_y + offset, px, shadow);
        self.draw_text(dst, text, x, baseline_y, px, color);
    }
}

/// Blend a glyph coverage mask (from `GlyphAtlas::glyph`) at integer position
/// with an explicit opacity multiplier. Used by the halftone/ascii overlays.
pub fn stamp_glyph_mask(
    dst: &mut Bitmap,
    g: &GlyphBitmap,
    ox: f32,
    oy: f32,
    color: [u8; 4],
    opacity: f32,
) {
    if g.width == 0 || g.height == 0 {
        return;
    }
    let x0 = ox.round() as i32;
    let y0 = oy.round() as i32;
    let luma_boost = 1.0;
    for gy in 0..g.height as i32 {
        for gx in 0..g.width as i32 {
            let a = g.alpha[(gy * g.width as i32 + gx) as usize] as f32 / 255.0;
            if a > 0.0 {
                dst.blend_coverage(
                    x0 + gx,
                    y0 + gy,
                    [color[0], color[1], color[2], 255],
                    clamp01(a * opacity * luma_boost),
                );
            }
        }
    }
}

/// Straight luminance of a pixel as 0..255 integer for fast paths.
#[inline]
pub fn gray8(l: f32) -> u8 {
    clamp_u8(l * 255.0)
}
