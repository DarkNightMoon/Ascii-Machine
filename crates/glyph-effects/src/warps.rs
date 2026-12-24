//! Coordinate warps used by the Distort post effects and the Distort styles.
//!
//! Every warp works by reverse mapping: for each destination pixel the
//! inverse displacement gives a source coordinate that is resampled
//! bilinearly, so output pixels are never left unwritten.

use glyph_core::Bitmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeMode {
    /// Coordinates outside the frame clamp to the nearest edge pixel.
    Clamp,
    /// Coordinates outside the frame become transparent black.
    Transparent,
}

#[inline]
fn sample(src: &Bitmap, x: f32, y: f32, edge: EdgeMode) -> [u8; 4] {
    match edge {
        EdgeMode::Clamp => src.sample_bilinear(
            x.clamp(0.5, src.width as f32 - 0.5),
            y.clamp(0.5, src.height as f32 - 0.5),
        ),
        EdgeMode::Transparent => src.sample_bilinear_inside(x, y),
    }
}

pub fn warp_with(
    src: &Bitmap,
    edge: EdgeMode,
    mut f: impl FnMut(f32, f32) -> (f32, f32),
) -> Bitmap {
    let mut out = Bitmap::new(src.width, src.height, [0, 0, 0, 0]);
    for y in 0..src.height {
        for x in 0..src.width {
            // Destination pixel centre in continuous coordinates.
            let (sx, sy) = f(x as f32 + 0.5, y as f32 + 0.5);
            out.set(x as i32, y as i32, sample(src, sx, sy, edge));
        }
    }
    out
}

/// Radial pinch. `amount > 0` pulls the centre inward; `radius_px` is the
/// affected radius; `amount_01` is in -1..1.
pub fn warp_pinch(
    src: &Bitmap,
    cx: f32,
    cy: f32,
    radius_px: f32,
    amount_01: f32,
    edge: EdgeMode,
) -> Bitmap {
    let r = radius_px.max(1.0);
    let k = amount_01.clamp(-1.0, 1.0) * 0.9;
    warp_with(src, edge, |x, y| {
        let dx = x - cx;
        let dy = y - cy;
        let d = (dx * dx + dy * dy).sqrt();
        if d >= r || d < 1e-4 {
            return (x, y);
        }
        let t = d / r;
        // Power curve: stronger towards the centre.
        let factor = 1.0 + k * (1.0 - t) * (1.0 - t);
        let src_r = d * factor;
        (cx + dx / d * src_r, cy + dy / d * src_r)
    })
}

/// Spherical lens magnification/demagnification inside `radius_px`.
pub fn warp_spherize(
    src: &Bitmap,
    cx: f32,
    cy: f32,
    radius_px: f32,
    amount_01: f32,
    edge: EdgeMode,
) -> Bitmap {
    let r = radius_px.max(1.0);
    let k = amount_01.clamp(-1.0, 1.0);
    warp_with(src, edge, |x, y| {
        let dx = x - cx;
        let dy = y - cy;
        let d = (dx * dx + dy * dy).sqrt();
        if d >= r || d < 1e-4 {
            return (x, y);
        }
        let t = d / r;
        // asin curve is the classic lens mapping; blend by amount.
        let mapped = t.asin() / std::f32::consts::FRAC_PI_2 * t / t.max(1e-4) * t; // asin(t)/ (pi/2) * t ... keep simple below
        let _ = mapped;
        let lens = t * (1.0 - k * 0.45) + (t.asin() / std::f32::consts::FRAC_PI_2) * k * 0.45;
        let src_r = r * lens.clamp(0.0, 1.2);
        (cx + dx / d * src_r, cy + dy / d * src_r)
    })
}

/// Twirl: rotation inside `radius_px` falling smoothly to zero at the edge.
pub fn warp_twirl(
    src: &Bitmap,
    cx: f32,
    cy: f32,
    radius_px: f32,
    angle_deg: f32,
    edge: EdgeMode,
) -> Bitmap {
    let r = radius_px.max(1.0);
    let a = angle_deg.to_radians();
    warp_with(src, edge, |x, y| {
        let dx = x - cx;
        let dy = y - cy;
        let d = (dx * dx + dy * dy).sqrt();
        if d >= r {
            return (x, y);
        }
        let t = 1.0 - d / r;
        let ang = -a * t * t;
        let (s, c) = ang.sin_cos();
        (cx + dx * c - dy * s, cy + dx * s + dy * c)
    })
}

/// Key `ripple` (labelled ZigZag in the reference): sawtooth displacement
/// perpendicular to the chosen axis. `amount_px` is peak displacement,
/// `wavelength_px` the tooth width.
pub fn warp_zigzag(
    src: &Bitmap,
    amount_px: f32,
    wavelength_px: f32,
    vertical: bool,
    horizontal: bool,
    phase: f32,
) -> Bitmap {
    let wl = wavelength_px.max(2.0);
    warp_with(src, EdgeMode::Clamp, |x, y| {
        let tri = |coord: f32| -> f32 {
            let p = ((coord + phase) / wl).fract();
            let p = if p < 0.0 { p + 1.0 } else { p };
            let t = 2.0 * p - 1.0; // -1..1 sawtooth
                                   // Symmetric zigzag (triangle wave) reads better than a hard sawtooth.
            2.0 * t.abs() - 1.0
        };
        let mut ox = x;
        let mut oy = y;
        if vertical {
            ox += tri(y) * amount_px;
        }
        if horizontal {
            oy += tri(x) * amount_px;
        }
        (ox, oy)
    })
}

/// Key `zigzag` (labelled Ripple in the reference): concentric rings from the
/// centre. `ridges` is the wave count inside `radius_px`.
pub fn warp_ripple(
    src: &Bitmap,
    cx: f32,
    cy: f32,
    radius_px: f32,
    ridges: f32,
    amount_px: f32,
    phase: f32,
) -> Bitmap {
    let r = radius_px.max(1.0);
    let n = ridges.max(1.0);
    warp_with(src, EdgeMode::Clamp, |x, y| {
        let dx = x - cx;
        let dy = y - cy;
        let d = (dx * dx + dy * dy).sqrt();
        if d < 1e-4 {
            return (x, y);
        }
        let fade = (1.0 - (d / r).clamp(0.0, 1.0)).powf(1.5);
        let wave = ((d / r) * n * std::f32::consts::TAU + phase).sin();
        let sd = d + wave * amount_px * fade;
        (cx + dx / d * sd, cy + dy / d * sd)
    })
}

/// Polar coordinate mapping. `mode_to_polar` maps the image into a disc
/// (angle → x, radius → y); the inverse unwraps a disc back to a rectangle.
pub fn warp_polar(src: &Bitmap, amount_01: f32, rotation_deg: f32, to_polar: bool) -> Bitmap {
    let w = src.width as f32;
    let h = src.height as f32;
    let max_r = w.min(h) * 0.5;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rot = rotation_deg.to_radians();
    let k = amount_01.clamp(0.0, 1.0);
    warp_with(src, EdgeMode::Transparent, |x, y| {
        if to_polar {
            // Destination is a square-ish disc; source is the unwrapped image.
            let dx = x - cx;
            let dy = y - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let t = d / max_r;
            let a = dy.atan2(dx) + std::f32::consts::PI + rot;
            let u = (a / std::f32::consts::TAU).fract();
            let sx = u * w;
            let sy = (1.0 - t.clamp(0.0, 1.0)) * h;
            let sx2 = (1.0 - k) * x + k * sx;
            let sy2 = (1.0 - k) * y + k * sy;
            (sx2, sy2)
        } else {
            // Destination is the unwrapped frame; source is scanned as a disc.
            let u = x / w;
            let v = 1.0 - y / h;
            let a = u * std::f32::consts::TAU - std::f32::consts::PI - rot;
            let r = v * max_r;
            let sx = cx + r * a.cos();
            let sy = cy + r * a.sin();
            ((1.0 - k) * x + k * sx, (1.0 - k) * y + k * sy)
        }
    })
}

/// Horizontal shear with an optional periodic modulation ("whip").
pub fn warp_shear(
    src: &Bitmap,
    amount_px: f32,
    period_px: f32,
    angle_deg: f32,
    phase: f32,
) -> Bitmap {
    let period = period_px.max(2.0);
    let sl = angle_deg.to_radians().tan();
    warp_with(src, EdgeMode::Clamp, |x, y| {
        let h = src.height as f32;
        let base = (y - h * 0.5) * sl;
        let wobble = (((y + phase) / period) * std::f32::consts::TAU).sin() * amount_px * 0.5;
        (x + base + wobble, y)
    })
}

/// Smooth smudge: bends pixels along a sheared, noise-modulated flow field.
pub fn warp_smudge(src: &Bitmap, strength: f32, radius_px: f32, seed: u32, phase: f32) -> Bitmap {
    let r = radius_px.max(1.0);
    warp_with(src, EdgeMode::Clamp, |x, y| {
        let fx = x + (y * 0.045 + phase * 0.3).sin() * r * 0.35;
        let fy = y + (x * 0.035 - phase * 0.25).cos() * r * 0.30;
        let n = ((fx * 12.9898 + fy * 78.233 + seed as f32).sin() * 43758.547).fract();
        let ang = (fx * 0.012 + fy * 0.008 + phase * 0.2).sin() * std::f32::consts::PI;
        let disp = strength * r * 0.5 * (0.5 + 0.5 * n);
        (fx + ang.cos() * disp, fy + ang.sin() * disp)
    })
}
