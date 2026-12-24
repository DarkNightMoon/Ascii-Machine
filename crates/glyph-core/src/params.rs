//! Typed parameter values and control descriptors.

use crate::color::{hex_to_rgb, rgb_to_hex};
use serde::{Deserialize, Serialize};

pub type Rgba = [u8; 4];

/// A parameter value stored in the flat state object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Num(f64),
    Str(String),
    Color([u8; 4]),
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Bool(_) | Value::Str(_) | Value::Color(_) => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<Rgba> {
        match self {
            Value::Color(c) => Some(*c),
            Value::Str(s) => hex_to_rgb(s),
            _ => None,
        }
    }

    /// Lenient float read (numbers or numeric strings).
    pub fn to_f32(&self) -> Option<f32> {
        match self {
            Value::Num(n) => Some(*n as f32),
            Value::Str(s) => s.trim().parse::<f32>().ok(),
            _ => None,
        }
    }

    pub fn to_i32(&self) -> Option<i32> {
        match self {
            Value::Num(n) => Some(*n as i32),
            Value::Str(s) => s.trim().parse::<i32>().ok(),
            _ => None,
        }
    }

    /// Parse a JSON value supplied by a client (recipe, MCP settings, project).
    pub fn from_json(v: &serde_json::Value) -> Option<Value> {
        match v {
            serde_json::Value::Bool(b) => Some(Value::Bool(*b)),
            serde_json::Value::Number(n) => n.as_f64().map(Value::Num),
            serde_json::Value::String(s) => Some(Value::Str(s.clone())),
            serde_json::Value::Array(a) => match a.as_slice() {
                [r, g, b, alpha] => {
                    let channel =
                        |v: &serde_json::Value| v.as_u64().filter(|n| *n <= 255).map(|n| n as u8);
                    Some(Value::Color([
                        channel(r)?,
                        channel(g)?,
                        channel(b)?,
                        channel(alpha)?,
                    ]))
                }
                _ => None,
            },
            _ => None,
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Value::Bool(b) => serde_json::Value::Bool(*b),
            Value::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 9e15 {
                    serde_json::json!(*n as i64)
                } else {
                    serde_json::json!(*n)
                }
            }
            Value::Str(s) => serde_json::Value::String(s.clone()),
            Value::Color(c) => serde_json::json!(c.to_vec()),
        }
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}
impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Value::Num(n)
    }
}
impl From<f32> for Value {
    fn from(n: f32) -> Self {
        Value::Num(n as f64)
    }
}
impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Value::Num(n as f64)
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Str(s.to_string())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Str(s)
    }
}
impl From<Rgba> for Value {
    fn from(c: Rgba) -> Self {
        Value::Color(c)
    }
}

/// Visual section a control belongs to in the property dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParamGroup {
    Style,
    Text,
    Color,
    Dither,
    Grid,
    Print,
    Geometry,
    Warp,
    Blur,
    Glitch,
    Light,
    Glass,
    Material,
    Motion,
    Depth,
    Effect,
    Grade,
}

impl ParamGroup {
    pub fn id(self) -> &'static str {
        match self {
            ParamGroup::Style => "style",
            ParamGroup::Text => "text",
            ParamGroup::Color => "color",
            ParamGroup::Dither => "dither",
            ParamGroup::Grid => "grid",
            ParamGroup::Print => "print",
            ParamGroup::Geometry => "geometry",
            ParamGroup::Warp => "warp",
            ParamGroup::Blur => "blur",
            ParamGroup::Glitch => "glitch",
            ParamGroup::Light => "light",
            ParamGroup::Glass => "glass",
            ParamGroup::Material => "material",
            ParamGroup::Motion => "motion",
            ParamGroup::Depth => "depth",
            ParamGroup::Effect => "effect",
            ParamGroup::Grade => "grade",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ParamGroup::Style => "Style",
            ParamGroup::Text => "Text",
            ParamGroup::Color => "Colour",
            ParamGroup::Dither => "Dither",
            ParamGroup::Grid => "Grid",
            ParamGroup::Print => "Print",
            ParamGroup::Geometry => "Geometry",
            ParamGroup::Warp => "Warp",
            ParamGroup::Blur => "Blur",
            ParamGroup::Glitch => "Glitch",
            ParamGroup::Light => "Light",
            ParamGroup::Glass => "Glass",
            ParamGroup::Material => "Material",
            ParamGroup::Motion => "Motion",
            ParamGroup::Depth => "Depth",
            ParamGroup::Effect => "Effect",
            ParamGroup::Grade => "Grade",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumKind {
    Float,
    Int,
}

/// Control type shown in the panel, plus its range for sliders.
#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Slider {
        kind: NumKind,
        min: f32,
        max: f32,
        step: f32,
        unit: &'static str,
    },
    Toggle,
    Select(&'static [&'static str]),
    Color,
    Text,
    Point,
}

/// Descriptor for one parameter.
#[derive(Clone, Debug)]
pub struct ParamSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub group: ParamGroup,
    pub control: Control,
    pub default: Value,
    /// Whether a non-default value of this key renders differently in the
    /// current mode. Used by `glyph-core::specs::controls_for_mode`.
    pub help: &'static str,
}

impl ParamSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn slider(
        key: &'static str,
        label: &'static str,
        group: ParamGroup,
        min: f32,
        max: f32,
        default: f32,
        step: f32,
        unit: &'static str,
    ) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Slider {
                kind: NumKind::Float,
                min,
                max,
                step,
                unit,
            },
            default: Value::Num(default as f64),
            help: "",
        }
    }

    pub fn integer(
        key: &'static str,
        label: &'static str,
        group: ParamGroup,
        min: f32,
        max: f32,
        default: i32,
        unit: &'static str,
    ) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Slider {
                kind: NumKind::Int,
                min,
                max,
                step: 1.0,
                unit,
            },
            default: Value::Num(default as f64),
            help: "",
        }
    }

    pub fn toggle(
        key: &'static str,
        label: &'static str,
        group: ParamGroup,
        default: bool,
    ) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Toggle,
            default: Value::Bool(default),
            help: "",
        }
    }

    pub fn select(
        key: &'static str,
        label: &'static str,
        group: ParamGroup,
        options: &'static [&'static str],
        default: &'static str,
    ) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Select(options),
            default: Value::Str(default.to_string()),
            help: "",
        }
    }

    pub fn color(key: &'static str, label: &'static str, group: ParamGroup, default: Rgba) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Color,
            default: Value::Str(rgb_to_hex(default)),
            help: "",
        }
    }

    pub fn text(
        key: &'static str,
        label: &'static str,
        group: ParamGroup,
        default: &'static str,
    ) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Text,
            default: Value::Str(default.to_string()),
            help: "",
        }
    }

    pub fn point(
        key: &'static str,
        label: &'static str,
        group: ParamGroup,
        dx: f32,
        dy: f32,
    ) -> Self {
        Self {
            key,
            label,
            group,
            control: Control::Point,
            default: Value::Str(format!("{dx},{dy}")),
            help: "",
        }
    }

    pub fn with_help(mut self, help: &'static str) -> Self {
        self.help = help;
        self
    }

    pub fn default_f32(&self) -> f32 {
        self.default.to_f32().unwrap_or(0.0)
    }

    pub fn default_bool(&self) -> bool {
        self.default.as_bool().unwrap_or(false)
    }

    pub fn default_str(&self) -> &str {
        self.default.as_str().unwrap_or("")
    }

    /// Clamp/normalise a value to this spec. Returns an error description when
    /// the value type cannot be coerced.
    pub fn coerce(&self, value: &Value) -> Result<Value, String> {
        match &self.control {
            Control::Slider { kind, min, max, .. } => {
                let n = value
                    .to_f32()
                    .ok_or_else(|| "expected a number".to_string())?;
                if !n.is_finite() {
                    return Err("number must be finite".into());
                }
                let n = n.clamp(*min, *max);
                Ok(match kind {
                    NumKind::Int => Value::Num(n.round() as f64),
                    NumKind::Float => Value::Num((((n * 1000.0).round()) / 1000.0) as f64),
                })
            }
            Control::Toggle => value
                .as_bool()
                .map(Value::Bool)
                .ok_or_else(|| "expected true or false".to_string()),
            Control::Select(options) => {
                let s = value
                    .as_str()
                    .ok_or_else(|| "expected a choice name".to_string())?;
                if options.contains(&s) {
                    Ok(Value::Str(s.to_string()))
                } else {
                    Err(format!("expected one of: {}", options.join(", ")))
                }
            }
            Control::Color => {
                let c = value.as_color().ok_or_else(|| {
                    "expected a colour (#rrggbb, #rrggbbaa or [r,g,b,a])".to_string()
                })?;
                Ok(Value::Str(rgb_to_hex(c)))
            }
            Control::Text => match value {
                Value::Str(s) => Ok(Value::Str(s.clone())),
                Value::Num(n) if n.fract() == 0.0 => Ok(Value::Str(format!("{}", *n as i64))),
                _ => Err("expected text".to_string()),
            },
            Control::Point => match value {
                Value::Str(s) => Ok(Value::Str(s.clone())),
                Value::Color(c) => Ok(Value::Str(format!("{},{}", c[0], c[1]))),
                _ => Err("expected \"x,y\" point".to_string()),
            },
        }
    }
}

/// Parse a `"x,y"` point into two normalised 0..100 fractions (stored 0..100).
pub fn parse_point(s: &str) -> (f32, f32) {
    let mut it = s.split(',').map(|p| p.trim().parse::<f32>().ok());
    let a = it.next().flatten();
    let b = it.next().flatten();
    match (a, b) {
        (Some(x), Some(y)) => (x.clamp(0.0, 100.0), y.clamp(0.0, 100.0)),
        _ => (50.0, 50.0),
    }
}
