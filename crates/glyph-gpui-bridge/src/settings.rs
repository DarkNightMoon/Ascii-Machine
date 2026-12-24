//! Persistent user preferences. Stored as JSON next to the project store so
//! theme, panel visibility, workspace and shortcut customisation survive
//! application restarts.

use crate::shortcuts::{Command, Shortcut, ShortcutMap};
use glyph_core::{codes, GlyphError, GlyphResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE_NAME: &str = "settings.json";
pub const MIN_AUTOSAVE_MS: u64 = 1000;
pub const MAX_AUTOSAVE_MS: u64 = 3_600_000;
pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 8.0;

fn default_zoom() -> f32 {
    1.0
}

fn default_split() -> f32 {
    0.5
}

fn default_autosave() -> u64 {
    glyph_project::store::AUTOSAVE_INTERVAL_S * 1000
}

fn default_workspace() -> String {
    "studio".to_string()
}

fn default_fps() -> f32 {
    24.0
}

/// User preferences that are not part of a project document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme_dark: bool,
    pub left_panel: bool,
    pub right_panel: bool,
    pub hide_panels: bool,
    pub workspace: String,
    pub allow_pro: bool,
    pub zoom: f32,
    pub compare_split: f32,
    pub autosave_interval_ms: u64,
    pub export_fps: f32,
    pub export_format: String,
    pub export_scale: f32,
    pub export_destination: String,
    pub last_import_dir: String,
    /// command id → shortcut string, only entries that differ from defaults.
    pub shortcut_overrides: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_dark: true,
            left_panel: true,
            right_panel: true,
            hide_panels: false,
            workspace: default_workspace(),
            allow_pro: true,
            zoom: default_zoom(),
            compare_split: default_split(),
            autosave_interval_ms: default_autosave(),
            export_fps: default_fps(),
            export_format: "png".to_string(),
            export_scale: 1.0,
            export_destination: String::new(),
            last_import_dir: String::new(),
            shortcut_overrides: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Clamp numeric values and drop invalid workspace or shortcut values.
    pub fn sanitized(mut self) -> Self {
        self.zoom = if self.zoom.is_finite() {
            self.zoom.clamp(MIN_ZOOM, MAX_ZOOM)
        } else {
            default_zoom()
        };
        self.compare_split = if self.compare_split.is_finite() {
            self.compare_split.clamp(0.0, 1.0)
        } else {
            default_split()
        };
        self.autosave_interval_ms = self
            .autosave_interval_ms
            .clamp(MIN_AUTOSAVE_MS, MAX_AUTOSAVE_MS);
        self.export_fps = if self.export_fps.is_finite() {
            self.export_fps.clamp(1.0, 120.0)
        } else {
            default_fps()
        };
        self.export_scale = if self.export_scale.is_finite() {
            self.export_scale.clamp(1.0, 4.0)
        } else {
            1.0
        };
        if !matches!(self.workspace.as_str(), "studio" | "flow" | "media") {
            self.workspace = default_workspace();
        }
        if !matches!(
            self.export_format.as_str(),
            "png" | "jpeg" | "webp" | "bmp" | "tiff" | "gif" | "mp4" | "webm"
        ) {
            self.export_format = "png".to_string();
        }
        let mut clean = BTreeMap::new();
        for (id, binding) in std::mem::take(&mut self.shortcut_overrides) {
            let known = Command::ALL.iter().any(|c| c.id() == id);
            if known && Shortcut::parse(&binding).is_some() {
                clean.insert(id, binding);
            }
        }
        self.shortcut_overrides = clean;
        self
    }

    /// Load settings. A missing or damaged file yields defaults plus a warning
    /// so a bad preferences file never prevents the application from starting.
    pub fn load(path: &Path) -> (Self, Option<String>) {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(s) => (s.sanitized(), None),
                Err(e) => (
                    Settings::default(),
                    Some(format!("settings were reset: {e}")),
                ),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Settings::default(), None),
            Err(e) => (
                Settings::default(),
                Some(format!("settings could not be read: {e}")),
            ),
        }
    }

    pub fn save(&self, path: &Path) -> GlyphResult<()> {
        let json = serde_json::to_vec_pretty(&self.clone().sanitized())
            .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("serialize settings: {e}")))?;
        glyph_project::store::write_atomic(path, &json)
    }

    /// Apply overrides on top of the default shortcut map.
    pub fn shortcut_map(&self) -> ShortcutMap {
        let mut map = ShortcutMap::defaults();
        for (id, binding) in &self.shortcut_overrides {
            if let Some(cmd) = Command::ALL.iter().copied().find(|c| c.id() == id) {
                let _ = map.rebind(cmd, binding);
            }
        }
        map
    }

    /// Record every binding that differs from the command default.
    pub fn record_shortcuts(&mut self, map: &ShortcutMap) {
        self.shortcut_overrides.clear();
        for cmd in Command::ALL {
            if let Some(current) = map.binding(cmd) {
                if cmd.default_shortcut() != Some(current.as_str()) {
                    self.shortcut_overrides
                        .insert(cmd.id().to_string(), current);
                }
            }
        }
    }
}
