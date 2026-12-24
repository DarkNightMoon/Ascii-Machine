//! Recipe format: `recipe:v1:<base64 of delta JSON>`, share links and the
//! `.glyphrecipe` file wrapper.
//!
//! Applying a recipe is reset-then-layer, never a patch, so two recipes do
//! not compound.

use base64::Engine;
use glyph_core::{GlyphError, GlyphResult, RenderMode, State};
use glyph_effects::grade::{Grade, TextLayer};
use glyph_effects::PostFx;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

pub const PREFIX: &str = "recipe:v1:";
pub const FILE_EXT: &str = ".glyphrecipe";
pub const FILE_FORMAT: &str = "glyph-recipe";
pub const FILE_VERSION: u32 = 1;
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// A style recipe: mode, parameter delta, post effects, grade and text layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    #[serde(default = "one")]
    pub v: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<String>,
    pub mode: String,
    #[serde(default)]
    pub params: BTreeMap<String, Json>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfx: Option<Json>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<Json>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Json>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

fn one() -> u32 {
    1
}

/// Outcome of applying a recipe: the resulting state plus an optional notice.
#[derive(Clone, Debug)]
pub struct Applied {
    pub state: State,
    pub post: PostFx,
    pub grade: Grade,
    pub text: Option<TextLayer>,
    pub notice: Option<String>,
}

impl Recipe {
    pub fn new(mode: RenderMode) -> Self {
        Self {
            v: 1,
            name: String::new(),
            description: String::new(),
            author: String::new(),
            tile: None,
            mode: mode.id().to_string(),
            params: BTreeMap::new(),
            pfx: None,
            grade: None,
            text: None,
            image: None,
        }
    }

    /// Capture the current editing state as a recipe.
    pub fn from_state(
        mode: RenderMode,
        state: &State,
        post: &PostFx,
        grade: &Grade,
        text: Option<&TextLayer>,
    ) -> Self {
        let delta = state.delta();
        let params = delta
            .into_iter()
            .filter_map(|(k, v)| serde_json::to_value(v).ok().map(|j| (k, j)))
            .collect();
        let pfx = post.to_json();
        let pfx = if pfx.as_object().map(|o| o.is_empty()).unwrap_or(true) {
            None
        } else {
            Some(pfx)
        };
        let grade = if grade.is_identity() {
            None
        } else {
            serde_json::to_value(grade).ok()
        };
        let text = text
            .filter(|t| !t.is_empty())
            .and_then(|t| serde_json::to_value(t).ok());
        Self {
            v: 1,
            name: String::new(),
            description: String::new(),
            author: String::new(),
            tile: None,
            mode: mode.id().into(),
            params,
            pfx,
            grade,
            text,
            image: None,
        }
    }

    pub fn mode_enum(&self) -> GlyphResult<RenderMode> {
        RenderMode::from_id(&self.mode).ok_or_else(|| {
            GlyphError::new(
                glyph_core::codes::INVALID_PARAMETER,
                format!("unknown render mode '{}'", self.mode),
            )
        })
    }

    /// Parse from untrusted JSON, rejecting unknown top-level keys.
    pub fn from_json(v: &Json) -> GlyphResult<Self> {
        let obj = v.as_object().ok_or_else(|| {
            GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                "recipe must be a JSON object",
            )
        })?;
        let allowed = [
            "v",
            "name",
            "description",
            "author",
            "tile",
            "mode",
            "params",
            "pfx",
            "grade",
            "text",
            "image",
        ];
        for k in obj.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(GlyphError::new(
                    glyph_core::codes::UNKNOWN_PARAMETER,
                    format!("unknown recipe key '{k}'"),
                ));
            }
        }
        let r: Recipe = serde_json::from_value(v.clone()).map_err(|e| {
            GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                format!("invalid recipe: {e}"),
            )
        })?;
        r.validate()?;
        Ok(r)
    }

    pub fn validate(&self) -> GlyphResult<()> {
        if self.v != 1 {
            return Err(GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                format!("unsupported recipe version {}", self.v),
            ));
        }
        self.mode_enum()?;
        let _ = State::reset_then_layer(self.mode_enum()?, &self.param_map()?)?;
        if let Some(pfx) = &self.pfx {
            PostFx::from_json(pfx)?;
        }
        if let Some(g) = &self.grade {
            Grade::from_json(g)
                .map_err(|e| GlyphError::new(glyph_core::codes::RECIPE_MALFORMED, e))?;
        }
        if let Some(t) = &self.text {
            TextLayer::from_json(t)
                .map_err(|e| GlyphError::new(glyph_core::codes::RECIPE_MALFORMED, e))?;
        }
        Ok(())
    }

    pub fn param_map(&self) -> GlyphResult<BTreeMap<String, glyph_core::Value>> {
        let mut out = BTreeMap::new();
        for (k, j) in &self.params {
            let v: glyph_core::Value = serde_json::from_value(j.clone()).map_err(|e| {
                GlyphError::new(
                    glyph_core::codes::INVALID_PARAMETER,
                    format!("param '{k}': {e}"),
                )
            })?;
            out.insert(k.clone(), v);
        }
        Ok(out)
    }

    /// Reset-then-layer application. A Pro style on a free tier falls back to
    /// the free default with a notice and the rest still applies.
    pub fn apply(&self, allow_pro: bool) -> GlyphResult<Applied> {
        let mut mode = self.mode_enum()?;
        let mut notice = None;
        if !allow_pro && !mode.is_free() {
            mode = mode.free_fallback();
            notice = Some(format!(
                "Pro style '{}' needs Pro; applied free style '{}' instead",
                self.mode,
                mode.id()
            ));
        }
        let state = State::reset_then_layer(mode, &self.param_map()?)?;
        let post = match &self.pfx {
            Some(j) => PostFx::from_json(j)?,
            None => PostFx::new(),
        };
        if !allow_pro && post.check_tier(false).is_err() {
            let mut filtered = PostFx::new();
            // Keep only free effects, parameter by parameter.
            if let Json::Object(map) = post.to_json() {
                for (k, v) in map {
                    let spec = glyph_effects::effect_spec(&k);
                    if spec.map(|s| !s.pro).unwrap_or(false) {
                        if let Json::Object(pm) = v {
                            if let Some(on) = pm.get("on").and_then(|b| b.as_bool()) {
                                if on {
                                    let _ = filtered.enable(&k);
                                }
                            }
                            for (pk, pv) in pm {
                                if pk == "on" {
                                    continue;
                                }
                                if let Ok(val) = serde_json::from_value::<glyph_core::Value>(pv) {
                                    let _ = filtered.set_param(&k, &pk, val);
                                }
                            }
                        }
                    }
                }
            }
            notice = Some("Some Pro effects need Pro and were skipped".into());
            return Ok(Applied {
                state,
                post: filtered,
                grade: self.grade_struct()?,
                text: self.text_struct()?,
                notice,
            });
        }
        Ok(Applied {
            state,
            post,
            grade: self.grade_struct()?,
            text: self.text_struct()?,
            notice,
        })
    }

    fn grade_struct(&self) -> GlyphResult<Grade> {
        match &self.grade {
            Some(g) => Grade::from_json(g)
                .map_err(|e| GlyphError::new(glyph_core::codes::RECIPE_MALFORMED, e)),
            None => Ok(Grade::default()),
        }
    }

    fn text_struct(&self) -> GlyphResult<Option<TextLayer>> {
        match &self.text {
            Some(t) => TextLayer::from_json(t)
                .map(Some)
                .map_err(|e| GlyphError::new(glyph_core::codes::RECIPE_MALFORMED, e)),
            None => Ok(None),
        }
    }

    /// The compact delta JSON carried by the recipe code (always has `v: 1`).
    pub fn delta_json(&self) -> Json {
        let mut m = serde_json::Map::new();
        m.insert("v".into(), json!(1));
        if !self.name.is_empty() {
            m.insert("name".into(), json!(self.name));
        }
        if !self.description.is_empty() {
            m.insert("description".into(), json!(self.description));
        }
        if !self.author.is_empty() {
            m.insert("author".into(), json!(self.author));
        }
        if let Some(t) = &self.tile {
            m.insert("tile".into(), json!(t));
        }
        m.insert("mode".into(), json!(self.mode));
        if !self.params.is_empty() {
            m.insert(
                "params".into(),
                serde_json::to_value(&self.params).unwrap_or(Json::Null),
            );
        }
        if let Some(p) = &self.pfx {
            m.insert("pfx".into(), p.clone());
        }
        if let Some(g) = &self.grade {
            m.insert("grade".into(), g.clone());
        }
        if let Some(t) = &self.text {
            m.insert("text".into(), t.clone());
        }
        if let Some(i) = &self.image {
            m.insert("image".into(), json!(i));
        }
        Json::Object(m)
    }

    /// Encode as `recipe:v1:<base64>`.
    pub fn encode(&self) -> String {
        let json = serde_json::to_vec(&self.delta_json()).unwrap_or_else(|_| b"{\"v\":1}".to_vec());
        format!("{PREFIX}{}", B64.encode(json))
    }

    /// Share link query: `?r=<payload>`.
    pub fn share_query(&self) -> String {
        format!("r={}", self.encode().trim_start_matches(PREFIX))
    }

    /// Decode from `recipe:v1:...` or a bare payload.
    pub fn decode(s: &str) -> GlyphResult<Self> {
        let s = s.trim();
        let payload = if let Some(rest) = s.strip_prefix(PREFIX) {
            rest
        } else if s.starts_with("recipe:") {
            return Err(GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                "unsupported recipe version",
            ));
        } else {
            s
        };
        let payload = payload
            .split(&['&', '#', '?'][..])
            .next()
            .unwrap_or(payload);
        let bytes = B64
            .decode(payload.trim_end_matches('='))
            .or_else(|_| {
                base64::engine::general_purpose::STANDARD_NO_PAD
                    .decode(payload.trim_end_matches('='))
            })
            .map_err(|_| {
                GlyphError::new(
                    glyph_core::codes::RECIPE_MALFORMED,
                    "recipe payload is not valid base64",
                )
            })?;
        let json: Json = serde_json::from_slice(&bytes).map_err(|e| {
            GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                format!("recipe JSON is invalid: {e}"),
            )
        })?;
        if json.get("v").and_then(|v| v.as_u64()) != Some(1) {
            return Err(GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                "recipe delta must carry v: 1",
            ));
        }
        Self::from_json(&json)
    }

    /// Extract a recipe from a share URL or query string (`?r=` or `&r=`).
    pub fn from_url(url: &str) -> GlyphResult<Self> {
        let r = url
            .split(['?', '&'])
            .find_map(|p| p.strip_prefix("r="))
            .ok_or_else(|| {
                GlyphError::new(
                    glyph_core::codes::RECIPE_MALFORMED,
                    "no r= parameter in link",
                )
            })?;
        Self::decode(r)
    }

    pub fn to_file_json(&self) -> Json {
        json!({ "format": FILE_FORMAT, "version": FILE_VERSION, "recipe": self.delta_json() })
    }

    pub fn from_file_json(v: &Json) -> GlyphResult<Self> {
        if v.get("format").and_then(|f| f.as_str()) != Some(FILE_FORMAT) {
            return Err(GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                "not a GLYPH recipe file",
            ));
        }
        let ver = v.get("version").and_then(|x| x.as_u64()).unwrap_or(0);
        if ver == 0 || ver > FILE_VERSION as u64 {
            return Err(GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                format!("unsupported recipe file version {ver}"),
            ));
        }
        let r = v.get("recipe").ok_or_else(|| {
            GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                "recipe file has no recipe body",
            )
        })?;
        Self::from_json(r)
    }

    pub fn save_file(&self, path: &std::path::Path) -> GlyphResult<()> {
        let text = serde_json::to_string_pretty(&self.to_file_json())
            .map_err(|e| GlyphError::new(glyph_core::codes::IO_ERROR, e.to_string()))?;
        std::fs::write(path, text).map_err(|e| {
            GlyphError::new(
                glyph_core::codes::IO_ERROR,
                format!("{}: {e}", path.display()),
            )
        })
    }

    pub fn load_file(path: &std::path::Path) -> GlyphResult<Self> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            GlyphError::new(
                glyph_core::codes::IO_ERROR,
                format!("{}: {e}", path.display()),
            )
        })?;
        let v: Json = serde_json::from_str(&text)
            .map_err(|e| GlyphError::new(glyph_core::codes::RECIPE_MALFORMED, e.to_string()))?;
        Self::from_file_json(&v)
    }
}
