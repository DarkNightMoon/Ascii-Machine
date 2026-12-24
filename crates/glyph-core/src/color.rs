//! Colour helpers shared by every crate.

pub type Rgb = [u8; 3];

#[inline]
pub fn clamp_u8(v: f32) -> u8 {
    if v.is_nan() || v <= 0.0 {
        0
    } else if v >= 255.0 {
        255
    } else {
        (v + 0.5) as u8
    }
}

#[inline]
pub fn clamp01(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// Rec. 709 luminance normalised to 0..1.
#[inline]
pub fn luma(c: [u8; 4]) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

#[inline]
pub fn luma_u8(r: u8, g: u8, b: u8) -> f32 {
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
}

/// Smooth luminance using sRGB-ish perceptual curve (keeps dark detail in ramps).
#[inline]
pub fn luma_perceptual(c: [u8; 4]) -> f32 {
    luma(c).powf(0.85)
}

#[inline]
pub fn lerp_rgb(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = clamp01(t);
    let inv = 1.0 - t;
    [
        clamp_u8(a[0] as f32 * inv + b[0] as f32 * t),
        clamp_u8(a[1] as f32 * inv + b[1] as f32 * t),
        clamp_u8(a[2] as f32 * inv + b[2] as f32 * t),
        clamp_u8(a[3] as f32 * inv + b[3] as f32 * t),
    ]
}

#[inline]
fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

/// RGB (0..255) to HSV with h in 0..360, s and v in 0..1.
pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == rf {
        60.0 * (((gf - bf) / d) % 6.0)
    } else if max == gf {
        60.0 * ((bf - rf) / d + 2.0)
    } else {
        60.0 * ((rf - gf) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = ((h % 360.0) + 360.0) % 360.0 / 60.0;
    let s = clamp01(s);
    let v = clamp01(v);
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [
        clamp_u8((r + m) * 255.0),
        clamp_u8((g + m) * 255.0),
        clamp_u8((b + m) * 255.0),
    ]
}

/// RGB to HSL: h 0..360, s 0..1, l 0..1.
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    let s = if d == 0.0 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs())
    };
    let h = if d == 0.0 {
        0.0
    } else if max == rf {
        60.0 * (((gf - bf) / d) % 6.0)
    } else if max == gf {
        60.0 * ((bf - rf) / d + 2.0)
    } else {
        60.0 * ((rf - gf) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    (h, s, l)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let h = ((h % 360.0) + 360.0) % 360.0 / 360.0;
    let s = clamp01(s);
    let l = clamp01(l);
    if s == 0.0 {
        let v = clamp_u8(l * 255.0);
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    [
        clamp_u8(hue_to_rgb(p, q, h + 1.0 / 3.0) * 255.0),
        clamp_u8(hue_to_rgb(p, q, h) * 255.0),
        clamp_u8(hue_to_rgb(p, q, h - 1.0 / 3.0) * 255.0),
    ]
}

pub fn hex_to_rgb(hex: &str) -> Option<[u8; 4]> {
    let h = hex.trim().trim_start_matches('#');
    let parse = |s: &str| u8::from_str_radix(s, 16).ok();
    match h.len() {
        3 => {
            let r = parse(&h[0..1])?;
            let g = parse(&h[1..2])?;
            let b = parse(&h[2..3])?;
            Some([r * 17, g * 17, b * 17, 255])
        }
        6 => Some([parse(&h[0..2])?, parse(&h[2..4])?, parse(&h[4..6])?, 255]),
        8 => Some([
            parse(&h[0..2])?,
            parse(&h[2..4])?,
            parse(&h[4..6])?,
            parse(&h[6..8])?,
        ]),
        _ => None,
    }
}

pub fn rgb_to_hex(c: [u8; 4]) -> String {
    if c[3] == 255 {
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    } else {
        format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
    }
}

pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let t = s.trim();
    match t.to_ascii_lowercase().as_str() {
        "white" => return Some([255, 255, 255, 255]),
        "black" => return Some([0, 0, 0, 255]),
        "red" => return Some([255, 0, 0, 255]),
        "green" => return Some([0, 200, 60, 255]),
        "blue" => return Some([0, 80, 255, 255]),
        "transparent" | "none" => return Some([0, 0, 0, 0]),
        _ => {}
    }
    hex_to_rgb(t)
}

/// Porter-Duff source-over for straight alpha 8-bit colours.
#[inline]
pub fn blend_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa = src[3] as f32 / 255.0;
    if sa >= 1.0 {
        return src;
    }
    if sa <= 0.0 {
        return dst;
    }
    let da = dst[3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return [0, 0, 0, 0];
    }
    let mix = |s: u8, d: u8| -> u8 {
        let v = (s as f32 * sa + d as f32 * da * (1.0 - sa)) / oa;
        clamp_u8(v)
    };
    [
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
        clamp_u8(oa * 255.0),
    ]
}

pub fn multiply(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    [
        clamp_u8(a[0] as f32 * b[0] as f32 / 255.0),
        clamp_u8(a[1] as f32 * b[1] as f32 / 255.0),
        clamp_u8(a[2] as f32 * b[2] as f32 / 255.0),
        a[3],
    ]
}

pub fn screen(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    [
        clamp_u8(255.0 - (255.0 - a[0] as f32) * (255.0 - b[0] as f32) / 255.0),
        clamp_u8(255.0 - (255.0 - a[1] as f32) * (255.0 - b[1] as f32) / 255.0),
        clamp_u8(255.0 - (255.0 - a[2] as f32) * (255.0 - b[2] as f32) / 255.0),
        a[3],
    ]
}

/// Smoothstep between edge0 and edge1.
#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-9 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = clamp01((x - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}
