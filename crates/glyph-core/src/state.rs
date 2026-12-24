//! Flat engine state.
//!
//! `State` is `{ mode, params }` where `params` is a flat key → value map using
//! the documented recipe keys (`fontSize`, `charSet`, `coverage`, `bgMode`,
//! `bgBlur`, `brightness`, `contrast`, `invert`, `invertImage`, mode settings).
//! Missing keys fall back to the spec defaults, so a state only stores what
//! differs from the defaults.

use crate::error::GlyphResult;
use crate::mode::RenderMode;
use crate::params::{parse_point, Value};
use crate::specs;
use crate::tiles::Tile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Recipe format version supported by this build.
pub const RECIPE_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(rename = "renderMode")]
    pub mode: RenderMode,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, Value>,
}

impl State {
    pub fn with_mode(mode: RenderMode) -> Self {
        Self {
            mode,
            params: BTreeMap::new(),
        }
    }

    /// Build the state for a style tile: mode plus pinned parameters.
    pub fn from_tile(tile: &Tile) -> GlyphResult<Self> {
        let mut s = State::with_mode(tile.mode);
        for (k, v) in tile.pinned {
            let val = Value::Str((*v).to_string());
            s.set(k, val)?;
        }
        Ok(s)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.params.get(key)
    }

    pub fn get_f64(&self, key: &str) -> f64 {
        if let Some(v) = self.params.get(key) {
            if let Some(n) = v.as_f64() {
                return n;
            }
            if let Some(n) = v.to_f32() {
                return n as f64;
            }
        }
        specs::spec(key)
            .map(|s| s.default_f32() as f64)
            .unwrap_or(0.0)
    }

    pub fn f32(&self, key: &str) -> f32 {
        self.get_f64(key) as f32
    }

    pub fn i32(&self, key: &str) -> i32 {
        self.get_f64(key).round() as i32
    }

    pub fn bool(&self, key: &str) -> bool {
        if let Some(v) = self.params.get(key) {
            if let Some(b) = v.as_bool() {
                return b;
            }
        }
        specs::spec(key).map(|s| s.default_bool()).unwrap_or(false)
    }

    pub fn str(&self, key: &str) -> &str {
        if let Some(v) = self.params.get(key) {
            if let Some(s) = v.as_str() {
                return s;
            }
        }
        specs::spec(key).map(|s| s.default_str()).unwrap_or("")
    }

    pub fn string(&self, key: &str) -> String {
        self.str(key).to_string()
    }

    pub fn color(&self, key: &str) -> [u8; 4] {
        if let Some(v) = self.params.get(key) {
            if let Some(c) = v.as_color() {
                return c;
            }
        }
        specs::spec(key)
            .and_then(|s| s.default.as_color())
            .unwrap_or([255, 255, 255, 255])
    }

    pub fn point(&self, key: &str) -> (f32, f32) {
        parse_point(self.str(key))
    }

    /// True when the key is explicitly set to a non-default value.
    pub fn is_modified(&self, key: &str) -> bool {
        match (self.params.get(key), specs::spec(key)) {
            (Some(v), Some(s)) => !values_equal(v, &s.default),
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// Validate and set one parameter. Unknown keys are rejected, values are
    /// clamped to the documented range. Returns the coerced value.
    pub fn set(&mut self, key: &str, value: Value) -> GlyphResult<Value> {
        let coerced = specs::coerce_param(key, &value)?;
        let default = specs::spec(key).map(|s| s.default.clone());
        if default.as_ref() == Some(&coerced) {
            self.params.remove(key);
        } else {
            self.params.insert(key.to_string(), coerced.clone());
        }
        Ok(coerced)
    }

    /// Reset the state to `mode` defaults and replay a validated delta.
    pub fn reset_then_layer(
        mode: RenderMode,
        delta: &BTreeMap<String, Value>,
    ) -> GlyphResult<Self> {
        let mut s = State::with_mode(mode);
        for (k, v) in delta {
            s.set(k, v.clone())?;
        }
        Ok(s)
    }

    /// Parameter delta against the defaults (what a recipe stores).
    pub fn delta(&self) -> BTreeMap<String, Value> {
        let mut out = BTreeMap::new();
        for (k, v) in &self.params {
            out.insert(k.clone(), v.clone());
        }
        out
    }

    /// Everything set explicitly (for persistence and debugging).
    pub fn explicit_params(&self) -> &BTreeMap<String, Value> {
        &self.params
    }

    /// All parameter keys (with defaults) that apply to the current mode:
    /// shared keys plus the mode's extra keys, in panel order.
    pub fn controls_for_mode(&self) -> Vec<(&'static crate::params::ParamSpec, Value)> {
        let extra = self.mode.extra_param_keys();
        let mut out = Vec::new();
        for s in specs::style_specs() {
            let shared = matches!(
                s.key,
                "fontSize"
                    | "charSet"
                    | "coverage"
                    | "bgMode"
                    | "bgBlur"
                    | "brightness"
                    | "contrast"
                    | "invert"
                    | "invertImage"
                    | "saturation"
                    | "hueShift"
                    | "gamma"
                    | "colorMode"
                    | "palette"
                    | "fgColor"
                    | "bgColor"
            );
            if shared || extra.contains(&s.key) {
                let v = self
                    .params
                    .get(s.key)
                    .cloned()
                    .unwrap_or_else(|| s.default.clone());
                out.push((s, v));
            }
        }
        out
    }

    /// Clear every parameter (back to defaults for the mode).
    pub fn reset_params(&mut self) {
        self.params.clear();
    }

    /// Typed JSON view of the state using spec defaults for missing keys.
    pub fn to_full_json(&self) -> serde_json::Value {
        let mut obj = serde_json::Map::new();
        obj.insert(
            "renderMode".into(),
            serde_json::Value::String(self.mode.id().to_string()),
        );
        let mut params = serde_json::Map::new();
        for s in specs::style_specs() {
            let v = self.params.get(s.key).unwrap_or(&s.default);
            params.insert(s.key.to_string(), v.to_json());
        }
        obj.insert("params".into(), serde_json::Value::Object(params));
        serde_json::Value::Object(obj)
    }
}

pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => (x - y).abs() < 1e-9,
        (Value::Color(x), Value::Color(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        _ => false,
    }
}

/// Clamp helper used by renderers reading unvalidated states (tests, flow
/// nodes) without failing the render.
pub fn clamp_param(state: &State, key: &str, min: f32, max: f32) -> f32 {
    state.f32(key).clamp(min, max)
}
