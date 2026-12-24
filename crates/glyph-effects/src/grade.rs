//! Final-pass grade: Levels, Curves, saturation/hue, colour overlay and
//! greyscale, and the text layer. These run after all 28 effects.

use glyph_core::color::{clamp_u8, hsl_to_rgb, luma, rgb_to_hsl};
use glyph_core::font::GlyphAtlas;
use glyph_core::params::Value;
use glyph_core::Bitmap;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Levels {
    #[serde(default)]
    pub in_black: f32,
    #[serde(default = "d_255")]
    pub in_white: f32,
    #[serde(default = "d_1")]
    pub gamma: f32,
    #[serde(default)]
    pub out_black: f32,
    #[serde(default = "d_255")]
    pub out_white: f32,
}

fn d_255() -> f32 {
    255.0
}
fn d_1() -> f32 {
    1.0
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            in_black: 0.0,
            in_white: 255.0,
            gamma: 1.0,
            out_black: 0.0,
            out_white: 255.0,
        }
    }
}

impl Levels {
    pub fn is_identity(&self) -> bool {
        self.in_black <= 0.0
            && self.in_white >= 255.0
            && (self.gamma - 1.0).abs() < 1e-4
            && self.out_black <= 0.0
            && self.out_white >= 255.0
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, v, lo, hi) in [
            ("inBlack", self.in_black, 0.0, 255.0),
            ("inWhite", self.in_white, 0.0, 255.0),
            ("gamma", self.gamma, 0.05, 5.0),
            ("outBlack", self.out_black, 0.0, 255.0),
            ("outWhite", self.out_white, 0.0, 255.0),
        ] {
            if !v.is_finite() || v < lo || v > hi {
                return Err(format!("{name} must be within {lo}..{hi}"));
            }
        }
        if self.in_white <= self.in_black {
            return Err("inWhite must be greater than inBlack".into());
        }
        Ok(())
    }

    #[inline]
    pub fn map(&self, v: f32) -> f32 {
        let x = ((v - self.in_black) / (self.in_white - self.in_black)).clamp(0.0, 1.0);
        let g = x.powf(1.0 / self.gamma.max(0.05));
        self.out_black + g * (self.out_white - self.out_black)
    }
}

/// A tone curve defined by control points in 0..1 (x ascending, at least 2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Curve {
    pub points: Vec<[f32; 2]>,
}

impl Default for Curve {
    fn default() -> Self {
        Self {
            points: vec![[0.0, 0.0], [1.0, 1.0]],
        }
    }
}

impl Curve {
    pub fn new(mut points: Vec<[f32; 2]>) -> Result<Self, String> {
        if points.len() < 2 {
            return Err("a curve needs at least 2 points".into());
        }
        for p in &points {
            if !p[0].is_finite()
                || !p[1].is_finite()
                || p[0] < 0.0
                || p[0] > 1.0
                || p[1] < 0.0
                || p[1] > 1.0
            {
                return Err("curve points must be within 0..1".into());
            }
        }
        points.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
        for w in points.windows(2) {
            if (w[1][0] - w[0][0]).abs() < 1e-4 {
                return Err("curve points must have distinct x values".into());
            }
        }
        Ok(Self { points })
    }

    /// Fritsch–Carlson monotone cubic Hermite interpolation.
    pub fn eval(&self, x: f32) -> f32 {
        let pts = &self.points;
        let n = pts.len();
        if n < 2 {
            return x;
        }
        let x = x.clamp(0.0, 1.0);
        if x <= pts[0][0] {
            return pts[0][1];
        }
        if x >= pts[n - 1][0] {
            return pts[n - 1][1];
        }
        let mut d = vec![0f32; n - 1];
        for i in 0..n - 1 {
            d[i] = (pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0]);
        }
        let mut m = vec![0f32; n];
        m[0] = d[0];
        m[n - 1] = d[n - 2];
        for i in 1..n - 1 {
            if d[i - 1] * d[i] <= 0.0 {
                m[i] = 0.0;
            } else {
                m[i] = (d[i - 1] + d[i]) * 0.5;
            }
        }
        // Limit slopes to keep monotonicity.
        for i in 0..n - 1 {
            if d[i].abs() < 1e-7 {
                m[i] = 0.0;
                m[i + 1] = 0.0;
                continue;
            }
            let a = m[i] / d[i];
            let b = m[i + 1] / d[i];
            let h = (a * a + b * b).sqrt();
            if h > 3.0 {
                let t = 3.0 / h;
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
        let mut i = 0;
        while i < n - 2 && x > pts[i + 1][0] {
            i += 1;
        }
        let h = pts[i + 1][0] - pts[i][0];
        let t = (x - pts[i][0]) / h;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        (h00 * pts[i][1] + h10 * h * m[i] + h01 * pts[i + 1][1] + h11 * h * m[i + 1])
            .clamp(0.0, 1.0)
    }

    /// Precompute a 256-entry lookup table.
    pub fn lut(&self) -> [u8; 256] {
        let mut lut = [0u8; 256];
        for (i, slot) in lut.iter_mut().enumerate() {
            *slot = clamp_u8(self.eval(i as f32 / 255.0) * 255.0);
        }
        lut
    }
}

/// The grade block of a look (stored under `grade` in recipes/projects).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Levels>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<Curve>,
    /// 100 is neutral, 0 greyscale, 200 double.
    #[serde(default = "d_100")]
    pub saturation: f32,
    /// Degrees -180..180.
    #[serde(default)]
    pub hue: f32,
    /// Optional full-frame colour overlay applied before the style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<String>,
    /// Overlay opacity 0..100.
    #[serde(default)]
    pub overlay_opacity: f32,
    #[serde(default)]
    pub greyscale: bool,
}

fn d_100() -> f32 {
    100.0
}

impl Default for Grade {
    fn default() -> Self {
        Self {
            levels: None,
            curve: None,
            saturation: 100.0,
            hue: 0.0,
            overlay: None,
            overlay_opacity: 0.0,
            greyscale: false,
        }
    }
}

impl Grade {
    pub fn is_identity(&self) -> bool {
        self.levels
            .as_ref()
            .map(|l| l.is_identity())
            .unwrap_or(true)
            && self.curve.is_none()
            && (self.saturation - 100.0).abs() < 1e-3
            && self.hue.abs() < 1e-3
            && !self.greyscale
            && (self.overlay.is_none() || self.overlay_opacity <= 0.0)
    }

    /// Validate against a JSON value (rejects unknown fields).
    pub fn from_json(v: &serde_json::Value) -> Result<Self, String> {
        let obj = v.as_object().ok_or("grade must be an object")?;
        let allowed = [
            "levels",
            "curve",
            "saturation",
            "hue",
            "overlay",
            "overlayOpacity",
            "greyscale",
        ];
        for k in obj.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("unknown grade key `{k}`"));
            }
        }
        let g: Grade = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
        if !(0.0..=200.0).contains(&g.saturation) {
            return Err("saturation must be within 0..200".into());
        }
        if !(-180.0..=180.0).contains(&g.hue) {
            return Err("hue must be within -180..180".into());
        }
        if !(0.0..=100.0).contains(&g.overlay_opacity) {
            return Err("overlayOpacity must be within 0..100".into());
        }
        if let Some(l) = &g.levels {
            l.validate()?;
        }
        if let Some(c) = &g.curve {
            Curve::new(c.points.clone())?;
        }
        Ok(g)
    }
}

/// Step 0 of the pipeline: colour overlay then optional greyscale. Applied to
/// the source before styling so the style sees the graded image.
pub fn apply_overlay(src: &mut Bitmap, grade: &Grade) {
    if let Some(hex) = &grade.overlay {
        if let Some(c) = glyph_core::color::parse_color(hex) {
            let a = (grade.overlay_opacity / 100.0).clamp(0.0, 1.0);
            if a > 0.0 {
                for px in src.data.chunks_exact_mut(4) {
                    px[0] = clamp_u8(px[0] as f32 * (1.0 - a) + c[0] as f32 * a);
                    px[1] = clamp_u8(px[1] as f32 * (1.0 - a) + c[1] as f32 * a);
                    px[2] = clamp_u8(px[2] as f32 * (1.0 - a) + c[2] as f32 * a);
                }
            }
        }
    }
    if grade.greyscale {
        for px in src.data.chunks_exact_mut(4) {
            let v = clamp_u8(luma([px[0], px[1], px[2], 255]) * 255.0);
            px[0] = v;
            px[1] = v;
            px[2] = v;
        }
    }
}

/// Apply levels and curve, then saturation/hue (step 9 of the pipeline).
pub fn apply_grade(img: &mut Bitmap, grade: &Grade) {
    let levels = grade.levels.as_ref().filter(|l| !l.is_identity());
    let curve_lut = grade.curve.as_ref().map(|c| c.lut());
    let sat = grade.saturation / 100.0;
    let hue = grade.hue;
    let do_colour = (sat - 1.0).abs() > 1e-3 || hue.abs() > 1e-3;

    if let Some(l) = levels {
        for px in img.data.chunks_exact_mut(4) {
            px[0] = clamp_u8(l.map(px[0] as f32));
            px[1] = clamp_u8(l.map(px[1] as f32));
            px[2] = clamp_u8(l.map(px[2] as f32));
        }
    }
    if let Some(lut) = &curve_lut {
        for px in img.data.chunks_exact_mut(4) {
            px[0] = lut[px[0] as usize];
            px[1] = lut[px[1] as usize];
            px[2] = lut[px[2] as usize];
        }
    }
    if do_colour {
        for px in img.data.chunks_exact_mut(4) {
            let (h, s, l) = rgb_to_hsl(px[0], px[1], px[2]);
            let rgb = hsl_to_rgb(h + hue, (s * sat).clamp(0.0, 1.0), l);
            px[0] = rgb[0];
            px[1] = rgb[1];
            px[2] = rgb[2];
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextLayer {
    #[serde(default)]
    pub text: String,
    /// Anchor position 0..100 (% of canvas width/height).
    #[serde(default = "d_50")]
    pub x: f32,
    #[serde(default = "d_90")]
    pub y: f32,
    /// Font size in 1080p reference pixels (scaled to the canvas).
    #[serde(default = "d_48")]
    pub size: f32,
    #[serde(default = "d_white")]
    pub color: String,
    /// 0..100.
    #[serde(default = "d_100")]
    pub opacity: f32,
    #[serde(default = "d_true")]
    pub shadow: bool,
    #[serde(default)]
    pub bold: bool,
    #[serde(default = "d_center")]
    pub align: String,
}

fn d_50() -> f32 {
    50.0
}
fn d_90() -> f32 {
    90.0
}
fn d_48() -> f32 {
    48.0
}
fn d_white() -> String {
    "#ffffff".into()
}
fn d_true() -> bool {
    true
}
fn d_center() -> String {
    "center".into()
}

impl Default for TextLayer {
    fn default() -> Self {
        Self {
            text: String::new(),
            x: 50.0,
            y: 90.0,
            size: 48.0,
            color: "#ffffff".into(),
            opacity: 100.0,
            shadow: true,
            bold: false,
            align: "center".into(),
        }
    }
}

impl TextLayer {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    pub fn from_json(v: &serde_json::Value) -> Result<Self, String> {
        let obj = v.as_object().ok_or("text layer must be an object")?;
        let allowed = [
            "text", "x", "y", "size", "color", "opacity", "shadow", "bold", "align",
        ];
        for k in obj.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("unknown text layer key `{k}`"));
            }
        }
        let t: TextLayer = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
        if t.text.chars().count() > 160 {
            return Err("text is limited to 160 characters".into());
        }
        if !["left", "center", "right"].contains(&t.align.as_str()) {
            return Err("align must be left, center or right".into());
        }
        if !(0.0..=100.0).contains(&t.opacity) {
            return Err("opacity must be within 0..100".into());
        }
        if !(4.0..=400.0).contains(&t.size) {
            return Err("size must be within 4..400".into());
        }
        if glyph_core::color::parse_color(&t.color).is_none() {
            return Err("color must be #rrggbb or #rrggbbaa".into());
        }
        Ok(t)
    }
}

/// Draw the text layer last, after the grade.
pub fn draw_text_layer(img: &mut Bitmap, layer: &TextLayer) {
    if layer.is_empty() {
        return;
    }
    let atlas = if layer.bold {
        GlyphAtlas::shared_bold()
    } else {
        GlyphAtlas::shared()
    };
    let scale = (img.width.min(img.height) as f32 / 1080.0).clamp(0.35, 4.0);
    let px = (layer.size * scale).max(6.0);
    let lines: Vec<&str> = layer.text.lines().collect();
    let line_h = px * 1.25;
    let x = layer.x / 100.0 * img.width as f32;
    let y = layer.y / 100.0 * img.height as f32;
    let mut base = [255u8, 255, 255, clamp_u8(layer.opacity / 100.0 * 255.0)];
    if let Some(c) = glyph_core::color::parse_color(&layer.color) {
        base = [
            c[0],
            c[1],
            c[2],
            clamp_u8(c[3] as f32 * layer.opacity / 100.0),
        ];
    }
    let shadow = [0u8, 0, 0, clamp_u8(base[3] as f32 * 0.65)];
    for (i, line) in lines.iter().enumerate() {
        let w = atlas.measure(line, px);
        let lx = match layer.align.as_str() {
            "left" => x,
            "right" => x - w,
            _ => x - w * 0.5,
        };
        let by = y - (lines.len() - 1 - i) as f32 * line_h;
        if layer.shadow {
            atlas.draw_text_shadow(img, line, lx, by, px, base, shadow, (px * 0.06).max(1.0));
        } else {
            atlas.draw_text(img, line, lx, by, px, base);
        }
    }
}

/// Read a `Value` map into a `Levels` (helper for the UI bridge).
pub fn levels_from_params(get: &dyn Fn(&str) -> f32) -> Levels {
    Levels {
        in_black: get("inBlack").clamp(0.0, 255.0),
        in_white: get("inWhite").clamp(0.0, 255.0),
        gamma: get("gamma").clamp(0.05, 5.0),
        out_black: get("outBlack").clamp(0.0, 255.0),
        out_white: get("outWhite").clamp(0.0, 255.0),
    }
}

pub fn param_value(v: &serde_json::Value) -> Option<Value> {
    Value::from_json(v)
}
