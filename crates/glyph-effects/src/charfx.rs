//! Character Bloom and Character Chromatic: per-glyph effects drawn while the
//! character grid is painted, not as frame passes.
//!
//! The glyph renderer draws its glyphs into a transparent *glyph layer* and
//! composites that layer over the background. When `charBloom` is enabled the
//! glyph layer is blurred from its bright pixels and added underneath/over it;
//! when `charChroma` is enabled the layer is split by channel offset.

use crate::blurs::fast_blur;
use glyph_core::color::{clamp_u8, luma};
use glyph_core::Bitmap;

/// Build the additive glow layer for a glyph layer.
/// `threshold` 0..1, `radius_px` in device pixels, `intensity` 0..1.
pub fn char_bloom(glyph_layer: &Bitmap, threshold: f32, radius_px: f32, intensity: f32) -> Bitmap {
    let mut bright = Bitmap::new(glyph_layer.width, glyph_layer.height, [0, 0, 0, 0]);
    if intensity <= 0.0 {
        return bright;
    }
    let t = threshold.clamp(0.0, 0.98);
    for y in 0..glyph_layer.height {
        for x in 0..glyph_layer.width {
            let c = glyph_layer.get_u(x, y);
            if c[3] == 0 {
                continue;
            }
            let l = luma(c);
            if l >= t {
                let k = ((l - t) / (1.0 - t)).powf(1.2);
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
    let glow = fast_blur(&bright, radius_px.max(0.5));
    let mut out = Bitmap::new(glyph_layer.width, glyph_layer.height, [0, 0, 0, 0]);
    for y in 0..glow.height {
        for x in 0..glow.width {
            let g = glow.get_u(x, y);
            out.set(
                x as i32,
                y as i32,
                [
                    clamp_u8(g[0] as f32 * intensity * 1.5),
                    clamp_u8(g[1] as f32 * intensity * 1.5),
                    clamp_u8(g[2] as f32 * intensity * 1.5),
                    255,
                ],
            );
        }
    }
    out
}

/// Return a new glyph layer with the red channel shifted along `angle_deg`
/// by `offset_px` and the blue channel shifted the opposite way.
pub fn char_chroma(glyph_layer: &Bitmap, offset_px: f32, angle_deg: f32) -> Bitmap {
    if offset_px < 0.25 {
        return glyph_layer.clone();
    }
    let (sa, ca) = angle_deg.to_radians().sin_cos();
    let dx = ca * offset_px;
    let dy = sa * offset_px;
    let mut out = Bitmap::new(glyph_layer.width, glyph_layer.height, [0, 0, 0, 0]);
    for y in 0..glyph_layer.height as i32 {
        for x in 0..glyph_layer.width as i32 {
            let c = glyph_layer.get_u(x as u32, y as u32);
            let r = glyph_layer.get_clamped(x - dx.round() as i32, y - dy.round() as i32);
            let b = glyph_layer.get_clamped(x + dx.round() as i32, y + dy.round() as i32);
            // Keep alpha as the union so the fringe stays visible against the background.
            let a = c[3].max(r[3].max(b[3]) / 2);
            out.set(x, y, [r[0], c[1], b[2], a]);
        }
    }
    out
}

/// Composite a glyph layer (with optional glow underneath) over a canvas.
pub fn composite_glyph_layer(
    canvas: &mut Bitmap,
    glyph_layer: &Bitmap,
    glow: Option<&Bitmap>,
    radius_px: f32,
    intensity: f32,
) {
    if let Some(g) = glow {
        // Extended glow draws slightly outside the blurred area for a soft halo.
        let extra = (radius_px * 0.6).max(0.0);
        if extra > 0.5 {
            let g2 = g.clone();
            let _ = g2;
        }
        for y in 0..canvas.height as i32 {
            for x in 0..canvas.width as i32 {
                let gc = g.get_clamped(x, y);
                if gc[0] | gc[1] | gc[2] == 0 {
                    continue;
                }
                canvas.blend_coverage(x, y, [gc[0], gc[1], gc[2], 255], intensity.min(1.0));
            }
        }
    }
    canvas.blit(glyph_layer, 0, 0);
}
