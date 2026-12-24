//! Versioned project document model.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

pub const FORMAT: &str = "glyph-project";
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub modified: String,
    #[serde(default)]
    pub app_version: String,
}

fn one() -> u32 {
    1
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self::new("Untitled", "")
    }
}

impl ProjectMeta {
    pub fn new(name: &str, now: &str) -> Self {
        Self {
            id: format!(
                "p-{:x}",
                now.bytes()
                    .fold(1469598103934665603u64, |h, b| (h ^ b as u64)
                        .wrapping_mul(1099511628211))
            ),
            name: name.to_string(),
            author: String::new(),
            description: String::new(),
            version: 1,
            created: now.to_string(),
            modified: now.to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// Where the source pixel data lives.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SourceRef {
    /// Bytes embedded in the project file (PNG), identified by a key in `assets`.
    Embedded {
        asset: String,
        name: String,
        width: u32,
        height: u32,
    },
    /// A path on disk, re-linked on open; never modified by GLYPH.
    External {
        path: String,
        width: u32,
        height: u32,
    },
    /// Video source: embedded still poster plus the external path and time.
    Video {
        path: String,
        poster: Option<String>,
        width: u32,
        height: u32,
        time: f64,
        duration: f64,
        fps: f64,
    },
    /// No source yet (blank canvas).
    #[default]
    None,
}

impl SourceRef {
    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            SourceRef::Embedded { width, height, .. }
            | SourceRef::External { width, height, .. }
            | SourceRef::Video { width, height, .. } => (*width, *height),
            SourceRef::None => (0, 0),
        }
    }
}

pub use glyph_core::Crop;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineState {
    #[serde(default)]
    pub fps: f32,
    #[serde(default = "two")]
    pub duration_s: f32,
    #[serde(default)]
    pub playhead_s: f32,
    #[serde(default)]
    pub loop_on: bool,
    #[serde(default)]
    pub keyframes: Vec<Json>,
    #[serde(default)]
    pub tracks: Vec<Json>,
}

fn two() -> f32 {
    2.0
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            fps: 24.0,
            duration_s: 2.0,
            playhead_s: 0.0,
            loop_on: true,
            keyframes: Vec::new(),
            tracks: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportConfig {
    #[serde(default)]
    pub format: String,
    #[serde(default = "one_f")]
    pub scale: f32,
    #[serde(default = "twenty_four")]
    pub fps: f32,
    #[serde(default = "two")]
    pub duration_s: f32,
    #[serde(default = "true_fn")]
    pub loop_on: bool,
    #[serde(default)]
    pub quality: u8,
    #[serde(default)]
    pub transparent: bool,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub destination: String,
    #[serde(default = "true_fn")]
    pub include_audio: bool,
    #[serde(default)]
    pub encoding: BTreeMap<String, Json>,
}

fn one_f() -> f32 {
    1.0
}
fn twenty_four() -> f32 {
    24.0
}
fn true_fn() -> bool {
    true
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            format: "png".into(),
            scale: 1.0,
            fps: 24.0,
            duration_s: 2.0,
            loop_on: true,
            quality: 90,
            transparent: false,
            filename: String::new(),
            destination: String::new(),
            include_audio: false,
            encoding: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowState {
    #[serde(default)]
    pub nodes: Vec<Json>,
    #[serde(default)]
    pub edges: Vec<Json>,
    #[serde(default = "default_view")]
    pub view: Json,
}

fn default_view() -> Json {
    json!({ "x": 0.0, "y": 0.0, "zoom": 1.0 })
}

impl Default for FlowState {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            view: default_view(),
        }
    }
}

/// The whole editable document stored in a project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    #[serde(default)]
    pub meta: ProjectMeta,
    #[serde(default)]
    pub source: SourceRef,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub params: BTreeMap<String, Json>,
    #[serde(default)]
    pub pfx: Option<Json>,
    #[serde(default)]
    pub grade: Option<Json>,
    #[serde(default)]
    pub text_layers: Vec<Json>,
    #[serde(default)]
    pub layers: Vec<Json>,
    #[serde(default)]
    pub crop: Crop,
    #[serde(default)]
    pub timeline: TimelineState,
    #[serde(default)]
    pub export: ExportConfig,
    #[serde(default)]
    pub flow: FlowState,
    #[serde(default)]
    pub generation_history: Vec<Json>,
    #[serde(default)]
    pub recipe_id: Option<String>,
    #[serde(default)]
    pub view: Json,
    /// Asset table: key → PNG bytes (embedded sources, generated images).
    #[serde(skip)]
    pub assets: BTreeMap<String, Vec<u8>>,
}

impl Document {
    pub fn new(name: &str, now: &str) -> Self {
        Self {
            meta: ProjectMeta::new(name, now),
            source: SourceRef::None,
            mode: "dither".into(),
            params: BTreeMap::new(),
            pfx: None,
            grade: None,
            text_layers: Vec::new(),
            layers: Vec::new(),
            crop: Crop::default(),
            timeline: TimelineState::default(),
            export: ExportConfig::default(),
            flow: FlowState {
                nodes: Vec::new(),
                edges: Vec::new(),
                view: json!({ "x": 0.0, "y": 0.0, "zoom": 1.0 }),
            },
            generation_history: Vec::new(),
            recipe_id: None,
            view: json!({}),
            assets: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !glyph_core::RenderMode::from_id(&self.mode).is_some() {
            return Err(format!("unknown render mode '{}'", self.mode));
        }
        self.crop.validate()?;
        if !(1.0..=4.0).contains(&self.export.scale) {
            return Err("export scale must be 1-4".into());
        }
        if self.export.fps <= 0.0 || self.export.fps > 120.0 {
            return Err("export fps must be in (0, 120]".into());
        }
        if self.timeline.fps <= 0.0 || self.timeline.duration_s <= 0.0 {
            return Err("timeline fps and duration must be positive".into());
        }
        if let SourceRef::Embedded { asset, .. } = &self.source {
            if !self.assets.contains_key(asset) {
                return Err(format!("embedded asset '{asset}' is missing"));
            }
        }
        Ok(())
    }

    /// Store PNG bytes and return the asset key.
    pub fn embed_png(&mut self, name: &str, png: Vec<u8>, width: u32, height: u32) -> String {
        let key = format!("src-{}", self.assets.len() + 1);
        self.assets.insert(key.clone(), png);
        self.source = SourceRef::Embedded {
            asset: key.clone(),
            name: name.to_string(),
            width,
            height,
        };
        key
    }

    /// Resolve the source to PNG bytes: embedded assets directly, external
    /// files from disk (validated as PNG by the media crate at load time).
    pub fn source_bytes(&self) -> Result<Vec<u8>, String> {
        match &self.source {
            SourceRef::Embedded { asset, .. } => self
                .assets
                .get(asset)
                .cloned()
                .ok_or_else(|| format!("embedded asset '{asset}' is missing")),
            SourceRef::External { path, .. } => {
                std::fs::read(path).map_err(|e| format!("external source '{path}': {e}"))
            }
            SourceRef::Video { path, .. } => {
                std::fs::read(path).map_err(|e| format!("video source '{path}': {e}"))
            }
            SourceRef::None => Err("project has no source image".into()),
        }
    }
}
