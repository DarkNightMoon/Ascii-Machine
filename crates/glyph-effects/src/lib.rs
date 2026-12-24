//! Post-effect engine: 28 passes in a fixed pipeline order, plus Levels,
//! Curves, a colour overlay/greyscale grade and a text layer.
//!
//! | Tier | Count | Effects |
//! |---|---|---|
//! | Free | 16 | advBlur, vignette, scanLines, bloom, charBloom, charChroma, chromatic, rgbSplit, crtCurve, filmGrain, pixelate, halftone, filmDust, noise, sharpen, threshold |
//! | Pro | 12 | glitch, ascii, reduceNoise, diffuse, fragment, pinch, spherize, twirl, ripple, zigzag, polar, shear |
//!
//! Character Bloom and Character Chromatic are per-glyph effects drawn while
//! the character grid is painted (`charfx::draw_char_bloom` /
//! `charfx::draw_char_chroma`), not frame passes.

pub mod blurs;
pub mod charfx;
pub mod grade;
pub mod passes;
pub mod warps;

use glyph_core::error::{GlyphError, GlyphResult};
use glyph_core::params::{ParamGroup, ParamSpec, Value};
use glyph_core::Bitmap;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use ParamGroup::Effect;

#[derive(Clone, Debug)]
pub struct EffectSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub pro: bool,
    pub params: Vec<ParamSpec>,
    pub help: &'static str,
}

impl EffectSpec {
    pub fn is_free(&self) -> bool {
        !self.pro
    }

    pub fn param(&self, key: &str) -> Option<&ParamSpec> {
        self.params.iter().find(|p| p.key == key)
    }

    pub fn default_f32(&self, key: &str) -> f32 {
        self.param(key).map(|p| p.default_f32()).unwrap_or(0.0)
    }

    pub fn default_bool(&self, key: &str) -> bool {
        self.param(key).map(|p| p.default_bool()).unwrap_or(false)
    }

    pub fn default_str(&self, key: &str) -> &str {
        self.param(key).map(|p| p.default_str()).unwrap_or("")
    }
}

fn fx(key: &'static str, label: &'static str, pro: bool, params: Vec<ParamSpec>) -> EffectSpec {
    EffectSpec {
        key,
        label,
        pro,
        params,
        help: "",
    }
}

fn pct(key: &'static str, label: &'static str, default: f32) -> ParamSpec {
    ParamSpec::slider(key, label, Effect, 0.0, 100.0, default, 1.0, "%")
}

fn px(key: &'static str, label: &'static str, min: f32, max: f32, default: f32) -> ParamSpec {
    ParamSpec::slider(key, label, Effect, min, max, default, 1.0, "px")
}

fn build_specs() -> Vec<EffectSpec> {
    vec![
        // ---- 1. Colour overlay → greyscale is a grade, not an effect ----
        // ---- 2. Blur ----
        fx(
            "advBlur",
            "Blur",
            false,
            vec![px("radius", "Radius", 0.0, 60.0, 8.0)],
        ),
        // ---- 3. Vignette, Scan Lines, Bloom ----
        fx(
            "vignette",
            "Vignette",
            false,
            vec![
                pct("intensity", "Intensity", 50.0),
                pct("softness", "Softness", 40.0),
            ],
        ),
        fx(
            "scanLines",
            "Scan Lines",
            false,
            vec![
                ParamSpec::integer("density", "Density", Effect, 40.0, 600.0, 200, "lines"),
                pct("intensity", "Intensity", 40.0),
            ],
        ),
        fx(
            "bloom",
            "Bloom",
            false,
            vec![
                pct("threshold", "Threshold", 70.0),
                px("radius", "Radius", 1.0, 60.0, 12.0),
                pct("intensity", "Intensity", 40.0),
            ],
        ),
        // ---- 4. Character bloom/chromatic (per glyph), Chromatic, RGB Split, CRT, Glitch, Grain ----
        fx(
            "charBloom",
            "Character Bloom",
            false,
            vec![
                pct("threshold", "Threshold", 60.0),
                px("radius", "Radius", 1.0, 40.0, 8.0),
                pct("intensity", "Intensity", 50.0),
            ],
        ),
        fx(
            "charChroma",
            "Character Chromatic",
            false,
            vec![
                px("offset", "Offset", 0.0, 40.0, 6.0),
                ParamSpec::integer("angle", "Angle", Effect, 0.0, 360.0, 0, "°"),
            ],
        ),
        fx(
            "chromatic",
            "Chromatic Aberration",
            false,
            vec![
                px("offset", "Offset", 0.0, 50.0, 8.0),
                ParamSpec::integer("angle", "Angle", Effect, 0.0, 360.0, 0, "°"),
            ],
        ),
        fx(
            "rgbSplit",
            "RGB Split",
            false,
            vec![
                px("offset", "Offset", 0.0, 50.0, 8.0),
                ParamSpec::integer("angle", "Angle", Effect, 0.0, 360.0, 0, "°"),
                ParamSpec::toggle("radial", "Radial", Effect, false),
            ],
        ),
        fx(
            "crtCurve",
            "CRT Curvature",
            false,
            vec![pct("amount", "Amount", 35.0)],
        ),
        fx(
            "glitch",
            "Glitch",
            true,
            vec![
                pct("intensity", "Intensity", 40.0),
                px("size", "Block size", 1.0, 100.0, 20.0),
                ParamSpec::integer("seed", "Seed", Effect, 0.0, 9999.0, 0, ""),
            ],
        ),
        fx(
            "filmGrain",
            "Film Grain",
            false,
            vec![pct("intensity", "Intensity", 20.0)],
        ),
        // ---- 5. Pixelate, Halftone ----
        fx(
            "pixelate",
            "Pixelate",
            false,
            vec![
                px("pixelSize", "Pixel size", 1.0, 80.0, 10.0),
                pct("roundness", "Roundness", 0.0),
            ],
        ),
        fx(
            "halftone",
            "Halftone",
            false,
            vec![
                px("size", "Screen size", 1.0, 80.0, 8.0),
                ParamSpec::integer("angle", "Angle", Effect, 0.0, 90.0, 45, "°"),
                ParamSpec::select(
                    "shape",
                    "Dot shape",
                    Effect,
                    &["circle", "square", "diamond"],
                    "circle",
                ),
            ],
        ),
        // ---- 6. Warps ----
        fx(
            "pinch",
            "Pinch",
            true,
            vec![
                ParamSpec::slider("amount", "Amount", Effect, -100.0, 100.0, 50.0, 1.0, "%"),
                pct("radius", "Radius", 50.0),
            ],
        ),
        fx(
            "spherize",
            "Spherize",
            true,
            vec![
                ParamSpec::slider("amount", "Amount", Effect, -100.0, 100.0, 50.0, 1.0, "%"),
                pct("radius", "Radius", 50.0),
            ],
        ),
        fx(
            "twirl",
            "Twirl",
            true,
            vec![
                ParamSpec::slider("angle", "Angle", Effect, -360.0, 360.0, 90.0, 1.0, "°"),
                pct("radius", "Radius", 50.0),
            ],
        ),
        fx(
            "ripple",
            "ZigZag",
            true,
            vec![
                pct("amount", "Amount", 30.0),
                px("wavelength", "Wavelength", 4.0, 100.0, 24.0),
            ],
        ),
        fx(
            "zigzag",
            "Ripple",
            true,
            vec![
                pct("amount", "Amount", 30.0),
                ParamSpec::integer("ridges", "Ridges", Effect, 1.0, 40.0, 6, ""),
                pct("radius", "Radius", 35.0),
                px("wave", "Wave", 4.0, 100.0, 24.0),
            ],
        ),
        fx("polar", "Polar", true, vec![pct("amount", "Amount", 100.0)]),
        fx(
            "shear",
            "Shear",
            true,
            vec![ParamSpec::slider(
                "amount", "Amount", Effect, -100.0, 100.0, 30.0, 1.0, "%",
            )],
        ),
        // ---- 7. Reduce Noise, Diffuse, Threshold, Fragment, ASCII ----
        fx(
            "reduceNoise",
            "Reduce Noise",
            true,
            vec![pct("strength", "Strength", 50.0)],
        ),
        fx(
            "diffuse",
            "Diffuse",
            true,
            vec![pct("amount", "Amount", 50.0)],
        ),
        fx(
            "threshold",
            "Threshold",
            false,
            vec![
                pct("level", "Level", 50.0),
                pct("softness", "Softness", 5.0),
            ],
        ),
        fx(
            "fragment",
            "Fragment",
            true,
            vec![
                px("size", "Block size", 1.0, 100.0, 20.0),
                pct("amount", "Amount", 50.0),
            ],
        ),
        fx(
            "ascii",
            "ASCII",
            true,
            vec![
                pct("level", "Level", 50.0),
                px("size", "Character size", 2.0, 24.0, 8.0),
                ParamSpec::integer("angle", "Angle", Effect, 0.0, 360.0, 0, "°"),
                pct("contrast", "Contrast", 50.0),
                ParamSpec::select(
                    "mode",
                    "Mode",
                    Effect,
                    &["foreground", "edge", "background"],
                    "foreground",
                ),
            ],
        ),
        // ---- 8. Film Dust, Sharpen, Noise ----
        fx(
            "filmDust",
            "Film Dust",
            false,
            vec![
                pct("amount", "Amount", 30.0),
                px("size", "Size", 1.0, 10.0, 3.0),
            ],
        ),
        fx(
            "sharpen",
            "Sharpen",
            false,
            vec![
                pct("amount", "Amount", 50.0),
                px("size", "Radius", 1.0, 10.0, 1.0),
            ],
        ),
        fx(
            "noise",
            "Noise",
            false,
            vec![
                pct("amount", "Amount", 20.0),
                px("size", "Grain size", 1.0, 4.0, 1.0),
                ParamSpec::toggle("colour", "Colour", Effect, false),
            ],
        ),
    ]
}

pub fn effect_specs() -> &'static [EffectSpec] {
    static SPECS: OnceLock<Vec<EffectSpec>> = OnceLock::new();
    SPECS.get_or_init(build_specs)
}

pub fn effect_spec(key: &str) -> Option<&'static EffectSpec> {
    effect_specs().iter().find(|s| s.key == key)
}

pub fn is_effect_key(key: &str) -> bool {
    effect_spec(key).is_some()
}

/// Frame-pass order (documented pipeline). Character Bloom/Chromatic are
/// listed in their per-glyph slot; `apply_post_fx` skips them because the
/// renderer draws them per glyph.
pub const PIPELINE_ORDER: &[&str] = &[
    "advBlur",
    "vignette",
    "scanLines",
    "bloom",
    "charBloom",
    "charChroma",
    "chromatic",
    "rgbSplit",
    "crtCurve",
    "glitch",
    "filmGrain",
    "pixelate",
    "halftone",
    "pinch",
    "spherize",
    "twirl",
    "ripple",
    "zigzag",
    "polar",
    "shear",
    "reduceNoise",
    "diffuse",
    "threshold",
    "fragment",
    "ascii",
    "filmDust",
    "sharpen",
    "noise",
];

/// Per-glyph effects: drawn inside glyph styles rather than as frame passes.
pub fn is_per_glyph_effect(key: &str) -> bool {
    key == "charBloom" || key == "charChroma"
}

pub fn pipeline_index(key: &str) -> usize {
    PIPELINE_ORDER
        .iter()
        .position(|k| *k == key)
        .unwrap_or(usize::MAX)
}

/// One entry in the post-effect stack: on (with per-property overrides) or off.
#[derive(Clone, Debug, PartialEq)]
pub enum FxEntry {
    On(BTreeMap<String, Value>),
    Off,
}

impl FxEntry {
    pub fn is_on(&self) -> bool {
        matches!(self, FxEntry::On(_))
    }
}

impl Serialize for FxEntry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            FxEntry::Off => s.serialize_bool(false),
            FxEntry::On(m) if m.is_empty() => s.serialize_bool(true),
            FxEntry::On(m) => m.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for FxEntry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = FxEntry;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("true, false, or an object of effect properties")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<FxEntry, E> {
                Ok(if v {
                    FxEntry::On(BTreeMap::new())
                } else {
                    FxEntry::Off
                })
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<FxEntry, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((k, v)) = map.next_entry::<String, serde_json::Value>()? {
                    let val = Value::from_json(&v)
                        .ok_or_else(|| de::Error::custom(format!("invalid value for `{k}`")))?;
                    out.insert(k, val);
                }
                Ok(FxEntry::On(out))
            }
        }
        d.deserialize_any(V)
    }
}

/// The post-effect stack of a look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct PostFx {
    pub entries: BTreeMap<String, FxEntry>,
}

impl PostFx {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enable(&mut self, key: &str) -> GlyphResult<()> {
        if !is_effect_key(key) {
            return Err(GlyphError::unknown_parameter(key));
        }
        self.entries
            .entry(key.to_string())
            .or_insert_with(|| FxEntry::On(BTreeMap::new()));
        Ok(())
    }

    pub fn disable(&mut self, key: &str) {
        if is_effect_key(key) {
            self.entries.insert(key.to_string(), FxEntry::Off);
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.entries.remove(key);
    }

    pub fn is_on(&self, key: &str) -> bool {
        matches!(self.entries.get(key), Some(FxEntry::On(_)))
    }

    pub fn is_explicitly_off(&self, key: &str) -> bool {
        matches!(self.entries.get(key), Some(FxEntry::Off))
    }

    pub fn toggle(&mut self, key: &str) -> GlyphResult<bool> {
        if self.is_on(key) {
            self.disable(key);
            Ok(false)
        } else {
            self.enable(key)?;
            Ok(true)
        }
    }

    pub fn set_param(&mut self, key: &str, name: &str, value: Value) -> GlyphResult<Value> {
        let spec = effect_spec(key).ok_or_else(|| GlyphError::unknown_parameter(key))?;
        let pspec = spec
            .param(name)
            .ok_or_else(|| GlyphError::unknown_parameter(name))?;
        let coerced = pspec
            .coerce(&value)
            .map_err(|r| GlyphError::invalid_parameter(name, r))?;
        let entry = self
            .entries
            .entry(key.to_string())
            .or_insert_with(|| FxEntry::On(BTreeMap::new()));
        match entry {
            FxEntry::On(m) => {
                if coerced == pspec.default {
                    m.remove(name);
                } else {
                    m.insert(name.to_string(), coerced.clone());
                }
            }
            FxEntry::Off => {
                let mut m = BTreeMap::new();
                if coerced != pspec.default {
                    m.insert(name.to_string(), coerced.clone());
                }
                *entry = FxEntry::On(m);
            }
        }
        Ok(coerced)
    }

    pub fn param_value(&self, key: &str, name: &str) -> Value {
        if let Some(FxEntry::On(m)) = self.entries.get(key) {
            if let Some(v) = m.get(name) {
                return v.clone();
            }
        }
        effect_spec(key)
            .and_then(|s| s.param(name))
            .map(|p| p.default.clone())
            .unwrap_or(Value::Num(0.0))
    }

    pub fn f32(&self, key: &str, name: &str) -> f32 {
        self.param_value(key, name).to_f32().unwrap_or(0.0)
    }

    pub fn bool(&self, key: &str, name: &str) -> bool {
        self.param_value(key, name).as_bool().unwrap_or(false)
    }

    pub fn str(&self, key: &str, name: &str) -> String {
        self.param_value(key, name)
            .as_str()
            .unwrap_or("")
            .to_string()
    }

    /// Enabled effects in pipeline order.
    pub fn active_ordered(&self) -> Vec<&'static EffectSpec> {
        let mut v: Vec<&'static EffectSpec> = self
            .entries
            .iter()
            .filter(|(k, e)| e.is_on() && effect_spec(k).is_some())
            .filter_map(|(k, _)| effect_spec(k))
            .collect();
        v.sort_by_key(|s| pipeline_index(s.key));
        v
    }

    /// Parse the recipe/MCP `pfx` object. Unknown effect keys or properties are
    /// rejected, exactly like unknown settings.
    pub fn from_json(v: &serde_json::Value) -> GlyphResult<Self> {
        let obj = v
            .as_object()
            .ok_or_else(|| GlyphError::invalid_parameter("pfx", "expected an object"))?;
        let mut out = PostFx::new();
        for (key, ev) in obj {
            let spec = effect_spec(key).ok_or_else(|| GlyphError::unknown_parameter(key))?;
            match ev {
                serde_json::Value::Bool(true) => {
                    out.entries
                        .insert(key.to_string(), FxEntry::On(BTreeMap::new()));
                }
                serde_json::Value::Bool(false) => {
                    out.entries.insert(key.to_string(), FxEntry::Off);
                }
                serde_json::Value::Object(props) => {
                    let mut m = BTreeMap::new();
                    for (name, pv) in props {
                        let pspec = spec.param(name).ok_or_else(|| {
                            GlyphError::unknown_parameter(&format!("{key}.{name}"))
                        })?;
                        let val = Value::from_json(pv).ok_or_else(|| {
                            GlyphError::invalid_parameter(name, "unsupported value type")
                        })?;
                        let coerced = pspec.coerce(&val).map_err(|r| {
                            GlyphError::invalid_parameter(&format!("{key}.{name}"), r)
                        })?;
                        m.insert(name.to_string(), coerced);
                    }
                    out.entries.insert(key.to_string(), FxEntry::On(m));
                }
                _ => {
                    return Err(GlyphError::invalid_parameter(
                        key,
                        "expected true, false or an object",
                    ))
                }
            }
        }
        Ok(out)
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    /// Errors when a Pro effect is enabled on a free tier.
    pub fn check_tier(&self, allow_pro: bool) -> GlyphResult<()> {
        if allow_pro {
            return Ok(());
        }
        for spec in self.active_ordered() {
            if spec.pro {
                return Err(GlyphError::new(
                    glyph_core::codes::EFFECT_NEEDS_PRO,
                    format!(
                        "{} needs Pro. It was not applied on this account.",
                        spec.label
                    ),
                )
                .with_details(serde_json::json!({ "effect": spec.key })));
            }
        }
        Ok(())
    }
}

/// Per-render context for frame-dependent effects and resolution scaling.
#[derive(Clone, Copy, Debug)]
pub struct FxContext {
    pub width: u32,
    pub height: u32,
    pub frame: u64,
    pub time: f64,
    /// Adaptive radius scale: `max(min(w,h), 64) / 1080`, clamped 0.35..4.
    pub scale: f32,
}

impl FxContext {
    pub fn new(width: u32, height: u32, frame: u64, time: f64) -> Self {
        let min_dim = width.min(height) as f32;
        let scale = (min_dim.max(64.0) / 1080.0).clamp(0.35, 4.0);
        Self {
            width,
            height,
            frame,
            time,
            scale,
        }
    }

    /// Scale a radius-like parameter (in 1080p reference pixels) to this canvas.
    pub fn px(&self, value: f32) -> f32 {
        value * self.scale
    }

    /// Sub-pixel-safe minimum device pixels for an effect footprint.
    pub fn at_least_one(&self, value: f32) -> f32 {
        value.max(1.0 / self.scale)
    }
}

/// Apply the enabled post effects to `img` in place, in pipeline order.
/// Per-glyph effects (charBloom, charChroma) are skipped here.
pub fn apply_post_fx(
    img: &mut Bitmap,
    post: &PostFx,
    ctx: &FxContext,
    allow_pro: bool,
) -> GlyphResult<()> {
    post.check_tier(allow_pro)?;
    for spec in post.active_ordered() {
        if is_per_glyph_effect(spec.key) {
            continue;
        }
        passes::apply_one(img, post, spec, ctx);
    }
    Ok(())
}
