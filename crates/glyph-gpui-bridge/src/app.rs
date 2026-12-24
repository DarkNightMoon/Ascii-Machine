//! Headless application controller. The GPUI views are thin: they draw this
//! state and call these methods. Keeping it free of GPUI lets every flow be
//! tested without a window.

use crate::history::History;
use crate::settings::{Settings, FILE_NAME as SETTINGS_FILE};
use crate::shortcuts::{Command, Shortcut, ShortcutMap};
use glyph_core::{codes, Bitmap, GlyphError, GlyphResult, RenderMode, State};
use glyph_effects::grade::{Grade, TextLayer};
use glyph_export::{CancelToken, ExportOptions, Format, Progress};
use glyph_flow::{Engine, Graph, RunContext};
use glyph_media::image_io;
use glyph_presets::Recipe;
use glyph_project::{Document, ExportConfig, ProjectStore, SourceRef};
use glyph_render::pipeline::{self, PipelineInput};
use glyph_render::RenderOptions;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workspace {
    Studio,
    Flow,
    Media,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub level: ToastLevel,
    pub code: Option<String>,
    pub message: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    ConfirmDiscard,
    ExportSheet,
    Shortcuts,
    Recover { name: String, path: Option<String> },
}

#[derive(Clone, Debug)]
pub enum ExportState {
    Idle,
    Running {
        progress: Arc<Mutex<Progress>>,
        cancel: CancelToken,
        out: PathBuf,
        started: Instant,
        result: Arc<Mutex<Option<GlyphResult<Vec<u8>>>>>,
    },
    Done {
        path: PathBuf,
        bytes: usize,
        elapsed_ms: u128,
    },
    Failed {
        code: String,
        message: String,
    },
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct PlaybackState {
    pub playing: bool,
    pub frame: u32,
    pub fps: f32,
    pub duration_s: f32,
    pub loop_on: bool,
    pub time: f64,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            playing: false,
            frame: 0,
            fps: 24.0,
            duration_s: 2.0,
            loop_on: true,
            time: 0.0,
        }
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn now_iso() -> String {
    glyph_project::store::now_iso()
}

pub struct App {
    pub store: ProjectStore,
    pub doc: Document,
    pub path: Option<PathBuf>,
    pub history: History,
    pub state: State,
    pub post: glyph_effects::PostFx,
    pub grade: Grade,
    pub text: Option<TextLayer>,
    pub source: Option<Bitmap>,
    pub preview: Option<Arc<Bitmap>>,
    pub render_ms: f64,
    pub render_error: Option<String>,
    pub allow_pro: bool,
    pub workspace: Workspace,
    pub shortcuts: ShortcutMap,
    pub toasts: Vec<Toast>,
    pub theme_dark: bool,
    pub left_panel: bool,
    pub right_panel: bool,
    pub palette_open: bool,
    pub palette_query: String,
    pub dialog: Option<Dialog>,
    pub zoom: f32,
    pub pan: (f32, f32),
    pub compare_on: bool,
    pub compare: f32,
    pub hide_panels: bool,
    pub flow: Graph,
    pub engine: Engine,
    pub flow_error: Option<String>,
    pub playback: PlaybackState,
    pub export: ExportState,
    pub autosave_last_ms: u64,
    pub autosave_interval_ms: u64,
    pub last_autosave_error: Option<String>,
    last_autosaved: Option<Document>,
    pub dirty: bool,
    pub status: String,
    pub generator: Option<glyph_ai::Generator>,
    pub assets: Option<glyph_assets::AssetStore>,
    pub active_provider: Option<String>,
    pub generation_progress: Option<glyph_ai::GenProgress>,
    pub preferences: Settings,
    pub video_path: Option<PathBuf>,
    pub video_info: Option<glyph_media::video::VideoInfo>,
    /// GPU post processor, attached by `enable_gpu_post`; `None` keeps the CPU
    /// grade path.
    pub gpu: Option<glyph_render::gpu::GpuPostProcessor>,
    pub gpu_status: String,
    pub video_playback: Option<glyph_media::player::Playback>,
    pub video_frame: Option<Arc<Bitmap>>,
    pub video_error: Option<String>,
    pub video_last_tick_ms: u64,
    pub video_decoded_frame: Option<u32>,
    pub flow_preview: Option<Arc<Bitmap>>,
    pub flow_evaluated: usize,
    pub flow_cached: usize,
}

impl App {
    pub fn new(data_dir: impl Into<PathBuf>, now_ms: u64) -> Self {
        let store = ProjectStore::new(data_dir);
        let doc = Document::new("Untitled", &now_iso());
        let mode = RenderMode::from_id(&doc.mode)
            .unwrap_or_else(|| RenderMode::from_id("dither").unwrap());
        let mut app = Self {
            store,
            doc,
            path: None,
            history: History::new(),
            state: State::with_mode(mode),
            post: glyph_effects::PostFx::new(),
            grade: Grade::default(),
            text: None,
            source: None,
            preview: None,
            render_ms: 0.0,
            render_error: None,
            allow_pro: true,
            workspace: Workspace::Studio,
            shortcuts: ShortcutMap::defaults(),
            toasts: Vec::new(),
            theme_dark: true,
            left_panel: true,
            right_panel: true,
            palette_open: false,
            palette_query: String::new(),
            dialog: None,
            zoom: 1.0,
            pan: (0.0, 0.0),
            compare_on: false,
            compare: 0.5,
            hide_panels: false,
            flow: Graph::new(),
            engine: Engine::new(),
            flow_error: None,
            playback: PlaybackState::default(),
            export: ExportState::Idle,
            autosave_last_ms: now_ms,
            autosave_interval_ms: glyph_project::store::AUTOSAVE_INTERVAL_S * 1000,
            last_autosave_error: None,
            last_autosaved: None,
            dirty: false,
            status: "Ready".into(),
            generator: None,
            assets: None,
            active_provider: None,
            generation_progress: None,
            preferences: Settings::default(),
            video_path: None,
            video_info: None,
            video_playback: None,
            video_frame: None,
            video_error: None,
            video_last_tick_ms: now_ms,
            video_decoded_frame: None,
            flow_preview: None,
            flow_evaluated: 0,
            flow_cached: 0,
            gpu: None,
            gpu_status: "CPU".into(),
        };
        app.history.reset(&app.doc);
        app.load_settings();
        app
    }

    // ---- persisted preferences ------------------------------------------------

    /// Try to attach a GPU post processor for preview grading. Falls back to
    /// the CPU path when no real adapter is available (for example the wgpu
    /// `noop` validation backend).
    pub fn enable_gpu_post(&mut self) -> bool {
        match glyph_render::gpu::GpuPostProcessor::new() {
            Ok(gpu) if !gpu.is_validation_only() => {
                self.gpu_status = format!("GPU post: {}", gpu.backend_name());
                self.gpu = Some(gpu);
                true
            }
            Ok(_) => {
                self.gpu_status = "CPU (no GPU adapter)".into();
                false
            }
            Err(e) => {
                self.gpu_status = format!("CPU ({e})");
                false
            }
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.store.data_dir.join(SETTINGS_FILE)
    }

    /// Read settings from disk, apply them, and return an optional warning
    /// when the file was damaged and defaults had to be used.
    pub fn load_settings(&mut self) -> Option<String> {
        let (settings, warning) = Settings::load(&self.settings_path());
        self.apply_settings(&settings);
        warning
    }

    /// Apply preferences to the live controller fields.
    pub fn apply_settings(&mut self, settings: &Settings) {
        let s = settings.clone().sanitized();
        self.theme_dark = s.theme_dark;
        self.left_panel = s.left_panel;
        self.right_panel = s.right_panel;
        self.hide_panels = s.hide_panels;
        self.allow_pro = s.allow_pro;
        self.zoom = s.zoom;
        self.compare = s.compare_split;
        self.autosave_interval_ms = s.autosave_interval_ms;
        self.workspace = match s.workspace.as_str() {
            "flow" => Workspace::Flow,
            "media" => Workspace::Media,
            _ => Workspace::Studio,
        };
        self.shortcuts = s.shortcut_map();
        self.doc.export = ExportConfig {
            format: s.export_format.clone(),
            scale: s.export_scale,
            fps: s.export_fps,
            ..self.doc.export.clone()
        };
        self.preferences = s;
    }

    /// Capture the live fields into a settings snapshot without writing it.
    pub fn snapshot_settings(&self) -> Settings {
        let mut s = self.preferences.clone();
        s.theme_dark = self.theme_dark;
        s.left_panel = self.left_panel;
        s.right_panel = self.right_panel;
        s.hide_panels = self.hide_panels;
        s.allow_pro = self.allow_pro;
        s.zoom = self.zoom;
        s.compare_split = self.compare;
        s.autosave_interval_ms = self.autosave_interval_ms;
        s.workspace = match self.workspace {
            Workspace::Studio => "studio",
            Workspace::Flow => "flow",
            Workspace::Media => "media",
        }
        .to_string();
        s.export_format = self.doc.export.format.clone();
        s.export_scale = self.doc.export.scale;
        s.export_fps = self.doc.export.fps;
        s.record_shortcuts(&self.shortcuts);
        s.sanitized()
    }

    /// Write current preferences to the settings file.
    pub fn save_settings(&mut self) -> GlyphResult<()> {
        let s = self.snapshot_settings();
        s.save(&self.settings_path())?;
        self.preferences = s;
        Ok(())
    }

    /// Change one persistent preference, apply it, and save it.
    pub fn update_settings(&mut self, f: impl FnOnce(&mut Settings)) -> GlyphResult<()> {
        let mut s = self.snapshot_settings();
        f(&mut s);
        self.apply_settings(&s);
        self.save_settings()
    }

    /// Rebind a command's shortcut, persist it, and reject invalid bindings.
    pub fn rebind_shortcut(&mut self, cmd: Command, binding: &str) -> GlyphResult<()> {
        let mut map = self.shortcuts.clone();
        map.rebind(cmd, binding)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        self.shortcuts = map;
        self.save_settings()
    }

    /// Restore all shortcuts to their defaults and persist the reset.
    pub fn reset_shortcuts(&mut self) -> GlyphResult<()> {
        self.shortcuts = ShortcutMap::defaults();
        self.preferences.shortcut_overrides.clear();
        self.save_settings()
    }

    // ---- notifications -------------------------------------------------

    pub fn toast(&mut self, level: ToastLevel, message: impl Into<String>) {
        self.toasts.push(Toast {
            level,
            code: None,
            message: message.into(),
            at_ms: now_ms(),
        });
        if self.toasts.len() > 8 {
            self.toasts.remove(0);
        }
    }

    pub fn error(&mut self, e: &GlyphError) {
        self.toasts.push(Toast {
            level: ToastLevel::Error,
            code: Some(e.code.clone()),
            message: e.message.clone(),
            at_ms: now_ms(),
        });
        if self.toasts.len() > 8 {
            self.toasts.remove(0);
        }
        self.status = e.message.clone();
    }

    pub fn dismiss_toast(&mut self, idx: usize) {
        if idx < self.toasts.len() {
            self.toasts.remove(idx);
        }
    }

    // ---- state <-> document ---------------------------------------------

    fn param_delta(&self) -> BTreeMap<String, Json> {
        self.state
            .delta()
            .into_iter()
            .filter_map(|(k, v)| serde_json::to_value(v).ok().map(|j| (k, j)))
            .collect()
    }

    /// Copy live editing fields into the document.
    pub fn sync_doc(&mut self) {
        self.doc.mode = self.state.mode.id().to_string();
        self.doc.params = self.param_delta();
        let pfx = self.post.to_json();
        self.doc.pfx = if pfx.as_object().map(|o| o.is_empty()).unwrap_or(true) {
            None
        } else {
            Some(pfx)
        };
        self.doc.grade = if self.grade.is_identity() {
            None
        } else {
            serde_json::to_value(&self.grade).ok()
        };
        self.doc.text_layers = self
            .text
            .iter()
            .filter(|t| !t.is_empty())
            .filter_map(|t| serde_json::to_value(t).ok())
            .collect();
        self.doc.timeline.playhead_s = self.playback.time as f32;
        self.doc.timeline.fps = self.playback.fps;
        self.doc.timeline.duration_s = self.playback.duration_s;
        self.doc.export = ExportConfig {
            format: "png".into(),
            scale: self.zoom.clamp(1.0, 4.0),
            fps: self.playback.fps,
            duration_s: self.playback.duration_s,
            loop_on: self.playback.loop_on,
            quality: 90,
            transparent: false,
            filename: String::new(),
            destination: String::new(),
            include_audio: false,
            encoding: BTreeMap::new(),
        };
        self.doc.flow = glyph_project::FlowState {
            nodes: self
                .flow
                .nodes
                .iter()
                .map(|n| serde_json::to_value(n).unwrap_or(Json::Null))
                .collect(),
            edges: self
                .flow
                .edges
                .iter()
                .map(|e| serde_json::to_value(e).unwrap_or(Json::Null))
                .collect(),
            view: serde_json::to_value(&self.flow.view).unwrap_or(Json::Null),
        };
    }

    /// Rebuild live fields from the document.
    pub fn load_doc(&mut self, doc: Document) {
        self.doc = doc;
        let mode = RenderMode::from_id(&self.doc.mode)
            .unwrap_or_else(|| RenderMode::from_id("dither").unwrap());
        let mut params = BTreeMap::new();
        for (k, j) in &self.doc.params {
            if let Ok(v) = serde_json::from_value::<glyph_core::Value>(j.clone()) {
                params.insert(k.clone(), v);
            }
        }
        self.state =
            State::reset_then_layer(mode, &params).unwrap_or_else(|_| State::with_mode(mode));
        self.post = self
            .doc
            .pfx
            .as_ref()
            .and_then(|j| glyph_effects::PostFx::from_json(j).ok())
            .unwrap_or_default();
        self.grade = self
            .doc
            .grade
            .as_ref()
            .and_then(|j| Grade::from_json(j).ok())
            .unwrap_or_default();
        self.text = self
            .doc
            .text_layers
            .first()
            .and_then(|j| TextLayer::from_json(j).ok());
        self.source = None;
        self.source = self.load_source_bitmap().ok();
        self.playback.frame = self.doc.timeline.playhead_s.max(0.0) as u32;
        self.playback.time = self.doc.timeline.playhead_s.max(0.0) as f64;
        self.playback.fps = if self.doc.timeline.fps > 0.0 {
            self.doc.timeline.fps
        } else {
            24.0
        };
        self.playback.duration_s = if self.doc.timeline.duration_s > 0.0 {
            self.doc.timeline.duration_s
        } else {
            2.0
        };
        self.playback.loop_on = self.doc.timeline.loop_on;
        let flow_json = serde_json::json!({ "version": 1, "nodes": self.doc.flow.nodes, "edges": self.doc.flow.edges, "view": self.doc.flow.view });
        self.flow = Graph::from_json(&flow_json).unwrap_or_default();
        self.engine.invalidate_all();
        self.history.reset(&self.doc);
        self.dirty = false;
        let _ = self.render_preview();
    }

    fn load_source_bitmap(&self) -> GlyphResult<Bitmap> {
        match &self.doc.source {
            SourceRef::Embedded { asset, .. } => {
                let bytes = self.doc.assets.get(asset).ok_or_else(|| {
                    GlyphError::new(
                        codes::MEDIA_DECODE_FAILED,
                        "embedded source asset is missing",
                    )
                })?;
                Ok(image_io::decode_png(bytes)?)
            }
            SourceRef::External { path, .. } => {
                Ok(image_io::decode_image_file(Path::new(path))?.bitmap)
            }
            SourceRef::Video { path, time, .. } => {
                glyph_media::video::decode_frame(Path::new(path), *time)
            }
            SourceRef::None => Err(GlyphError::new(
                codes::MEDIA_DECODE_FAILED,
                "no source image loaded",
            )),
        }
    }

    fn checkpoint(&mut self, label: &str) {
        self.sync_doc();
        self.history.push(&self.doc, label);
        self.dirty = true;
    }

    // ---- document operations ----------------------------------------------

    pub fn new_project(&mut self) {
        self.sync_doc();
        let doc = Document::new("Untitled", &now_iso());
        self.path = None;
        self.load_doc(doc);
        self.dialog = None;
        self.toast(ToastLevel::Info, "New project");
    }

    /// Load a still image as the project source.
    pub fn import_image_bytes(&mut self, name: &str, bytes: &[u8]) -> GlyphResult<()> {
        let decoded = image_io::decode_image(bytes)?;
        self.checkpoint("Import image");
        let png = image_io::encode_png(&decoded.bitmap, None)?;
        let w = decoded.bitmap.width;
        let h = decoded.bitmap.height;
        self.source = Some(decoded.bitmap);
        self.doc.embed_png(name, png, w, h);
        self.doc.crop = Default::default();
        self.doc.meta.name = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();
        self.render_preview()?;
        if let Some(recipe) = decoded.recipe {
            if let Ok(r) = Recipe::decode(&recipe) {
                let _ = self.apply_recipe(&r);
            }
        }
        Ok(())
    }

    pub fn import_image_file(&mut self, path: &Path) -> GlyphResult<()> {
        let meta = std::fs::metadata(path)
            .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
        if meta.len() > glyph_media::HARD_CEILING {
            return Err(GlyphError::new(
                codes::MEDIA_HARD_CEILING,
                format!(
                    "file is {:.1} MB; anything over {} MB is refused without decoding",
                    meta.len() as f64 / 1048576.0,
                    glyph_media::HARD_CEILING / 1048576
                ),
            ));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image")
            .to_string();
        self.import_image_bytes(&name, &bytes)
    }

    pub fn import_video_file(&mut self, path: &Path) -> GlyphResult<()> {
        let info = glyph_media::video::probe(path)?;
        let frame = glyph_media::video::decode_frame(path, 0.0)?;
        self.checkpoint("Import video");
        let png = image_io::encode_png(&frame, None)?;
        let key = "video-poster".to_string();
        self.doc.assets.insert(key.clone(), png);
        self.doc.source = SourceRef::Video {
            path: path.to_string_lossy().to_string(),
            poster: Some(key),
            width: info.width,
            height: info.height,
            time: 0.0,
            duration: info.duration,
            fps: info.fps as f64,
        };
        self.source = Some(frame);
        self.playback = PlaybackState {
            playing: false,
            frame: 0,
            fps: info.fps,
            duration_s: info.duration as f32,
            loop_on: true,
            time: 0.0,
        };
        self.render_preview()?;
        Ok(())
    }

    /// Extract the crop/flip/rotation view of the source.
    pub fn set_crop(&mut self, crop: glyph_project::Crop) -> GlyphResult<()> {
        crop.validate()
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        self.checkpoint("Crop");
        self.doc.crop = crop;
        self.render_preview()?;
        Ok(())
    }

    pub fn set_mode(&mut self, mode_id: &str) -> GlyphResult<()> {
        let mode = RenderMode::from_id(mode_id).ok_or_else(|| {
            GlyphError::new(
                codes::UNKNOWN_PARAMETER,
                format!("unknown mode '{mode_id}'"),
            )
        })?;
        self.checkpoint("Change style");
        self.state = State::with_mode(mode);
        self.sync_doc();
        self.render_preview()?;
        Ok(())
    }

    pub fn set_param(&mut self, key: &str, value: glyph_core::Value) -> GlyphResult<()> {
        self.checkpoint("Change parameter");
        match self.state.set(key, value) {
            Ok(_) => {
                self.sync_doc();
                self.render_preview()?;
                Ok(())
            }
            Err(e) => {
                if let Some((d, _)) = self.history.undo(&self.doc) {
                    self.load_doc(d);
                }
                Err(e)
            }
        }
    }

    pub fn reset_params(&mut self) {
        self.checkpoint("Reset parameters");
        self.state.reset_params();
        self.sync_doc();
        let _ = self.render_preview();
    }

    pub fn randomize_seed(&mut self) {
        let seed = (now_ms() as u32).wrapping_mul(2654435761) % 100_000;
        let _ = self.set_param("seed", glyph_core::Value::Num(seed as f64));
    }

    pub fn apply_recipe(&mut self, r: &Recipe) -> GlyphResult<()> {
        let applied = r.apply(self.allow_pro)?;
        self.checkpoint("Apply recipe");
        self.state = applied.state;
        self.post = applied.post;
        self.grade = applied.grade;
        self.text = applied.text;
        self.doc.recipe_id = Some(r.name.clone());
        self.sync_doc();
        if let Some(n) = applied.notice {
            self.toast(ToastLevel::Warning, n);
        }
        self.render_preview()?;
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        self.sync_doc();
        if let Some((d, label)) = self.history.undo(&self.doc) {
            self.load_doc_preserving_history(d);
            self.status = format!("Undo: {label}");
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        self.sync_doc();
        if let Some((d, label)) = self.history.redo(&self.doc) {
            self.load_doc_preserving_history(d);
            self.status = format!("Redo: {label}");
            true
        } else {
            false
        }
    }

    /// Swap the document without clearing the undo stacks.
    fn load_doc_preserving_history(&mut self, doc: Document) {
        let undo = std::mem::take(&mut self.history);
        self.load_doc(doc);
        self.history = undo;
        self.dirty = true;
    }

    // ---- rendering --------------------------------------------------------

    /// Render the Studio preview from the current source and state.
    pub fn render_preview(&mut self) -> GlyphResult<()> {
        let _ = self.render_preview_inner();
        Ok(())
    }

    fn render_preview_inner(&mut self) -> Option<()> {
        let src = match &self.source {
            Some(s) => s.clone(),
            None => {
                self.preview = None;
                self.render_error = None;
                return None;
            }
        };
        // Proxy: keep the preview under ~1.2 megapixels for responsiveness.
        let px = src.width as u64 * src.height as u64;
        let proxy = if px > 1_200_000 {
            (1_200_000f64 / px as f64).sqrt() as f32
        } else {
            1.0
        };
        let input_bmp = if proxy < 1.0 {
            let w = ((src.width as f32 * proxy).round() as u32).max(1);
            let h = ((src.height as f32 * proxy).round() as u32).max(1);
            let mut small = Bitmap::new(w, h, [0, 0, 0, 255]);
            for y in 0..h {
                for x in 0..w {
                    small.set(
                        x as i32,
                        y as i32,
                        src.get_clamped(
                            ((x as f32 + 0.5) * src.width as f32 / w as f32) as i32,
                            ((y as f32 + 0.5) * src.height as f32 / h as f32) as i32,
                        ),
                    );
                }
            }
            small
        } else {
            src
        };
        let opts = RenderOptions {
            frame: self.playback.frame as u64,
            time: self.playback.time,
            animate: self.playback.playing || self.playback.frame > 0 || self.playback.time > 0.0,
            allow_pro: self.allow_pro,
        };
        let started = Instant::now();
        let mut pin = PipelineInput::new(&self.state, &self.post, &self.grade)
            .with_text(self.text.as_ref())
            .with_crop(self.doc.crop)
            .with_options(opts);
        if let Some(gpu) = &self.gpu {
            pin = pin.with_gpu(gpu);
        }
        let res = pipeline::render(&input_bmp, &pin);
        self.render_ms = started.elapsed().as_secs_f64() * 1000.0;
        match res {
            Ok(img) => {
                self.preview = Some(Arc::new(img));
                self.render_error = None;
            }
            Err(e) => {
                self.render_error = Some(format!("{}: {}", e.code, e.message));
            }
        }
        Some(())
    }

    // ---- flow ------------------------------------------------------------

    pub fn run_flow(&mut self) -> GlyphResult<()> {
        self.sync_doc();
        let mut ctx = RunContext::new();
        ctx.allow_pro = self.allow_pro;
        if let Some(s) = &self.source {
            ctx.images.insert("source".into(), s.clone());
            ctx.images.insert("video".into(), s.clone());
        }
        match self.engine.run(&self.flow, &ctx) {
            Ok(res) => {
                self.flow_error = None;
                self.flow_preview = res.final_image(&self.flow);
                self.flow_evaluated = res.evaluated.len();
                self.flow_cached = res.cached.len();
                self.status = format!(
                    "Flow: {} evaluated, {} cached",
                    res.evaluated.len(),
                    res.cached.len()
                );
                Ok(())
            }
            Err(e) => {
                self.flow_error = Some(e.message.clone());
                self.error(&e);
                Err(e)
            }
        }
    }

    // ---- keyboard ---------------------------------------------------------

    pub fn handle_shortcut(&mut self, ev: &Shortcut) -> Option<Command> {
        let cmd = self.shortcuts.resolve(ev)?;
        self.dispatch(cmd);
        Some(cmd)
    }

    /// Execute a command. Returns true when the command was handled.
    pub fn dispatch(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::NewProject => {
                self.new_project();
            }
            Command::OpenProject => self.status = "Choose a project file to open".into(),
            Command::SaveProject => {
                if let Some(p) = self.path.clone() {
                    if let Err(e) = self.save_to(&p) {
                        self.error(&e);
                    }
                } else {
                    self.dialog = Some(Dialog::ExportSheet);
                }
            }
            Command::SaveProjectAs => self.dialog = Some(Dialog::ExportSheet),
            Command::ImportImage | Command::ImportVideo => {
                self.status = "Choose a file to import".into()
            }
            Command::Export => self.dialog = Some(Dialog::ExportSheet),
            Command::QuickExport => {
                let opts = ExportOptions {
                    format: Format::Png,
                    scale: 1.0,
                    ..Default::default()
                };
                let dest = self
                    .path
                    .as_ref()
                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
                    .join(format!("{}.png", self.doc.meta.name));
                if let Err(e) = self.start_export(opts, dest) {
                    self.error(&e);
                }
            }
            Command::Undo => {
                self.undo();
            }
            Command::Redo => {
                self.redo();
            }
            Command::StudioWorkspace => self.workspace = Workspace::Studio,
            Command::FlowWorkspace => self.workspace = Workspace::Flow,
            Command::MediaWorkspace => self.workspace = Workspace::Media,
            Command::GenerativePanel | Command::HelpShortcuts => {
                self.dialog = Some(Dialog::Shortcuts)
            }
            Command::ToggleLeftPanel => self.left_panel = !self.left_panel,
            Command::ToggleRightPanel => self.right_panel = !self.right_panel,
            Command::FitView => {
                self.zoom = 1.0;
                self.pan = (0.0, 0.0);
            }
            Command::ZoomIn => self.zoom = (self.zoom * 1.25).min(8.0),
            Command::ZoomOut => self.zoom = (self.zoom / 1.25).max(0.1),
            Command::Zoom100 => self.zoom = 1.0,
            Command::CompareOriginal => self.compare_on = !self.compare_on,
            Command::PlayPause => {
                self.playback.playing = !self.playback.playing;
                let _ = self.render_preview();
            }
            Command::PrevFrame => {
                self.playback.playing = false;
                self.playback.frame = self.playback.frame.saturating_sub(1);
                self.playback.time = self.playback.frame as f64 / self.playback.fps.max(1.0) as f64;
                let _ = self.render_preview();
            }
            Command::NextFrame => {
                self.playback.playing = false;
                let max = ((self.playback.duration_s * self.playback.fps).round() as u32)
                    .saturating_sub(1);
                self.playback.frame = (self.playback.frame + 1).min(max);
                self.playback.time = self.playback.frame as f64 / self.playback.fps.max(1.0) as f64;
                let _ = self.render_preview();
            }
            Command::Fullscreen => self.hide_panels = !self.hide_panels,
            Command::CommandPalette => {
                self.palette_open = !self.palette_open;
                self.palette_query.clear();
            }
            Command::ToggleTheme => self.theme_dark = !self.theme_dark,
            Command::ResetParams => self.reset_params(),
            Command::RandomizeSeed => self.randomize_seed(),
            Command::DuplicateNode => {
                if let Some(id) = self.flow.view.selected.first().cloned() {
                    if let Ok(new_id) = self.flow.duplicate_node(&id) {
                        self.flow.select(&[new_id]);
                    }
                }
            }
            Command::DeleteSelection => {
                let sel = self.flow.view.selected.clone();
                for id in &sel {
                    self.flow.remove_node(id);
                    self.engine.invalidate(&self.flow, id);
                }
                self.flow.view.selected.clear();
            }
            Command::OrganiseGraph => {
                self.flow.auto_layout(280.0, 160.0);
            }
            Command::CancelJob => self.cancel_export(),
        }
        true
    }

    // ---- generative and asset library -------------------------------------------

    /// Run a generative preset with the configured provider and adopt the
    /// result as the project source.
    #[allow(clippy::too_many_arguments)]
    pub fn generate(
        &mut self,
        preset_id: &str,
        strength: f32,
        aspect: &str,
        resolution: &str,
        direction: &str,
        provider_id: Option<&str>,
        now_ms: u64,
    ) -> GlyphResult<()> {
        let mut req =
            glyph_ai::Generator::request_for(preset_id, strength, aspect, resolution, direction)?;
        if let Some(src) = &self.source {
            req.source_jpeg = Some(glyph_ai::Generator::source_jpeg(src)?);
            req.consent_to_send_source = true;
        }
        let gen = self.generator.as_mut().ok_or_else(|| {
            GlyphError::new(
                codes::GEN_PROVIDER_UNAVAILABLE,
                "no generative provider is configured",
            )
        })?;
        let provider_id = match provider_id {
            Some(p) => p.to_string(),
            None => gen.choose_provider(preset_id)?.id().to_string(),
        };
        let progress_cell = std::cell::RefCell::new(None);
        let res = {
            let mut progress = |p: glyph_ai::GenProgress| {
                *progress_cell.borrow_mut() = Some(p);
            };
            gen.generate(&req, &provider_id, now_ms, &mut progress, &|| false)
        };
        self.generation_progress = progress_cell.into_inner();
        let img = res?;
        let png = image_io::encode_png(&img.bitmap, None)?;
        let w = img.bitmap.width;
        let h = img.bitmap.height;
        self.checkpoint("Generate image");
        self.source = Some(img.bitmap);
        let key = format!("gen-{}", self.doc.generation_history.len() + 1);
        self.doc.assets.insert(key.clone(), png);
        self.doc.source = SourceRef::Embedded {
            asset: key,
            name: format!("{preset_id}.png"),
            width: w,
            height: h,
        };
        self.doc.generation_history.push(serde_json::json!({
            "preset": preset_id, "prompt": req.prompt, "strength": strength, "aspect": aspect, "resolution": resolution,
            "provider": img.provider, "model": img.model, "seed": img.seed, "revisedPrompt": img.revised_prompt, "at": now_ms,
        }));
        if let Some(store) = &self.assets {
            let _ = store.import_bytes(
                &format!("{preset_id}.png"),
                glyph_assets::AssetKind::Generated,
                &self.doc.assets.values().last().cloned().unwrap_or_default(),
                now_ms as i64,
                serde_json::json!({ "preset": preset_id, "provider": img.provider }),
            );
        }
        self.render_preview()?;
        Ok(())
    }

    /// Add a file to the asset library (favorites/recents/collections).
    pub fn add_to_library(&self, path: &Path, now_ms: i64) -> GlyphResult<i64> {
        let store = self
            .assets
            .as_ref()
            .ok_or_else(|| GlyphError::new(codes::STORAGE_ERROR, "asset library is not open"))?;
        let kind = if glyph_media::limits::is_video_path(&path.to_string_lossy()) {
            glyph_assets::AssetKind::Video
        } else {
            glyph_assets::AssetKind::Image
        };
        let a = store.import_file(path, kind, now_ms)?;
        store.touch(a.id, now_ms)?;
        Ok(a.id)
    }

    // ---- project files ------------------------------------------------------

    pub fn save_to(&mut self, path: &Path) -> GlyphResult<()> {
        self.sync_doc();
        let mut doc = self.doc.clone();
        let p = if path.extension().is_none() {
            path.with_extension(glyph_project::PROJECT_EXT)
        } else {
            path.to_path_buf()
        };
        self.store.save(&p, &mut doc)?;
        self.doc = doc;
        self.path = Some(p.clone());
        self.store.clear_recovery(Some(&p));
        self.history.mark_saved(&self.doc);
        self.dirty = false;
        self.status = format!("Saved {}", p.display());
        self.toast(
            ToastLevel::Success,
            format!(
                "Saved {}",
                p.file_name().and_then(|n| n.to_str()).unwrap_or("project")
            ),
        );
        Ok(())
    }

    pub fn open_path(&mut self, path: &Path) -> GlyphResult<()> {
        let outcome = self.store.open(path)?;
        self.path = Some(path.to_path_buf());
        self.load_doc(outcome.document);
        if let Some(n) = outcome.notice {
            self.toast(ToastLevel::Warning, n);
        } else {
            self.toast(
                ToastLevel::Info,
                format!(
                    "Opened {}",
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("project")
                ),
            );
        }
        Ok(())
    }

    /// Startup crash recovery: returns whether a recovery dialog was raised.
    pub fn startup_recovery(&mut self, now_ms: u64) -> bool {
        self.autosave_last_ms = now_ms;
        if !self.store.crashed_last_run() {
            return false;
        }
        let list = self.store.list_recovery();
        // Ignore recovery files that match a cleanly saved project.
        let stale: Vec<_> = list
            .into_iter()
            .filter(|(_, proj, _)| {
                proj.as_ref()
                    .map(|p| {
                        self.store
                            .recover(Some(Path::new(p)))
                            .ok()
                            .flatten()
                            .is_some()
                    })
                    .unwrap_or(true)
            })
            .collect();
        if let Some((p, proj, name)) = stale.first() {
            if let Ok(Some(doc)) = self.store.recover(proj.as_deref().map(Path::new)) {
                self.dialog = Some(Dialog::Recover {
                    name: name.clone(),
                    path: proj.clone(),
                });
                self.doc = doc;
                let _ = p;
                return true;
            }
        }
        false
    }

    pub fn accept_recovery(&mut self, adopt: bool) {
        if adopt {
            let path = match &self.dialog {
                Some(Dialog::Recover { path, .. }) => path.clone(),
                _ => None,
            };
            self.path = path.map(PathBuf::from);
            let doc = self.doc.clone();
            self.load_doc(doc);
            self.dirty = true;
            self.toast(ToastLevel::Success, "Recovered unsaved project");
        } else {
            let path = match &self.dialog {
                Some(Dialog::Recover { path, .. }) => path.clone(),
                _ => None,
            };
            self.store.clear_recovery(path.as_deref().map(Path::new));
            let doc = Document::new("Untitled", &now_iso());
            self.load_doc(doc);
        }
        self.dialog = None;
        let _ = self.store.begin_session();
    }

    /// Call regularly from the UI event loop; autosaves when the interval has
    /// elapsed and there are unsaved changes.
    pub fn tick(&mut self, now_ms: u64) -> bool {
        if now_ms.saturating_sub(self.autosave_last_ms) < self.autosave_interval_ms {
            return false;
        }
        self.autosave_last_ms = now_ms;
        if !self.dirty {
            return false;
        }
        self.sync_doc();
        if self.last_autosaved.as_ref() == Some(&self.doc) {
            return false;
        }
        let mut doc = self.doc.clone();
        match self.store.autosave(self.path.as_deref(), &mut doc) {
            Ok(p) => {
                self.last_autosave_error = None;
                self.last_autosaved = Some(self.doc.clone());
                let _ = p;
                true
            }
            Err(e) => {
                self.last_autosave_error = Some(e.message);
                false
            }
        }
    }

    // ---- export jobs -----------------------------------------------------------

    pub fn start_export(&mut self, opts: ExportOptions, dest: PathBuf) -> GlyphResult<()> {
        let mut opts = opts;
        opts.crop = self.doc.crop;
        glyph_export::validate_options(&opts)?;
        let src = self.source.clone().ok_or_else(|| {
            GlyphError::new(
                codes::EXPORT_SOURCE_TOO_LARGE,
                "import an image before exporting",
            )
        })?;
        if matches!(self.export, ExportState::Running { .. }) {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "an export is already running",
            ));
        }
        let state = self.state.clone();
        let post = self.post.clone();
        let grade = self.grade.clone();
        let text = self.text.clone();
        let progress = Arc::new(Mutex::new(Progress::default()));
        let cancel = CancelToken::new();
        let p2 = progress.clone();
        let c2 = cancel.clone();
        let started = Instant::now();
        let result: Arc<Mutex<Option<GlyphResult<Vec<u8>>>>> = Arc::new(Mutex::new(None));
        let r2 = result.clone();
        std::thread::spawn(move || {
            let mut cb = |p: Progress| {
                if let Ok(mut g) = p2.lock() {
                    *g = p;
                }
            };
            let res = glyph_export::export(
                &src,
                &state,
                &post,
                &grade,
                text.as_ref(),
                &opts,
                &mut cb,
                &c2,
            );
            if let Ok(mut g) = r2.lock() {
                *g = Some(res);
            }
        });
        self.export = ExportState::Running {
            progress,
            cancel,
            out: dest,
            started,
            result,
        };
        Ok(())
    }

    pub fn cancel_export(&mut self) {
        if let ExportState::Running { cancel, .. } = &self.export {
            cancel.cancel();
        }
    }

    /// Poll a finished export job; transitions to Done/Failed/Cancelled.
    pub fn poll_export(&mut self) -> bool {
        let (out, started, res_arc) = match &self.export {
            ExportState::Running {
                out,
                started,
                result,
                ..
            } => (out.clone(), *started, result.clone()),
            _ => return false,
        };
        let taken = res_arc.lock().ok().and_then(|mut g| g.take());
        let Some(res) = taken else { return false };
        match res {
            Ok(bytes) => match glyph_export::save_to_file(&out, &bytes) {
                Ok(p) => {
                    self.export = ExportState::Done {
                        path: p.clone(),
                        bytes: bytes.len(),
                        elapsed_ms: started.elapsed().as_millis(),
                    };
                    self.toast(ToastLevel::Success, format!("Exported {}", p.display()));
                }
                Err(e) => {
                    self.export = ExportState::Failed {
                        code: e.code.clone(),
                        message: e.message.clone(),
                    };
                    self.error(&e);
                }
            },
            Err(e) => {
                if e.message.contains("cancelled") {
                    self.export = ExportState::Cancelled;
                    self.toast(ToastLevel::Info, "Export cancelled");
                } else {
                    self.export = ExportState::Failed {
                        code: e.code.clone(),
                        message: e.message.clone(),
                    };
                    self.error(&e);
                }
            }
        }
        true
    }

    // ---- GPUI view helpers ---------------------------------------------------

    pub fn checkpoint_ui(&mut self, label: &str) {
        self.checkpoint(label);
    }

    pub fn toggle_theme(&mut self) -> GlyphResult<()> {
        let dark = !self.theme_dark;
        self.update_settings(|s| s.theme_dark = dark)
    }

    pub fn toggle_left_panel(&mut self) -> GlyphResult<()> {
        let next = !self.left_panel;
        self.update_settings(|s| s.left_panel = next)
    }

    pub fn toggle_right_panel(&mut self) -> GlyphResult<()> {
        let next = !self.right_panel;
        self.update_settings(|s| s.right_panel = next)
    }

    pub fn toggle_hide_panels(&mut self) -> GlyphResult<()> {
        let next = !self.hide_panels;
        self.update_settings(|s| s.hide_panels = next)
    }

    pub fn set_zoom(&mut self, zoom: f32) -> GlyphResult<()> {
        self.update_settings(|s| s.zoom = zoom)
    }

    pub fn set_workspace(&mut self, ws: Workspace) -> GlyphResult<()> {
        self.workspace = ws;
        self.save_settings()
    }

    pub fn toggle_post_effect(&mut self, key: &str) -> GlyphResult<bool> {
        let spec =
            glyph_effects::effect_spec(key).ok_or_else(|| GlyphError::unknown_parameter(key))?;
        if spec.pro && !self.allow_pro {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                format!(
                    "'{}' is a Pro effect; enable Pro effects in Settings",
                    spec.label
                ),
            ));
        }
        let mut post = self.post.clone();
        let on = post.toggle(key)?;
        self.checkpoint("Toggle effect");
        self.post = post;
        self.sync_doc();
        self.render_preview()?;
        Ok(on)
    }

    /// Change the state parameter live (no undo checkpoint); call
    /// `checkpoint_ui` once when the drag starts.
    pub fn set_param_live(&mut self, key: &str, value: glyph_core::Value) -> GlyphResult<()> {
        let mut state = self.state.clone();
        state.set(key, value)?;
        self.state = state;
        self.sync_doc();
        self.render_preview()
    }

    pub fn reset_mode_params_live(&mut self) -> GlyphResult<()> {
        self.checkpoint_ui("Reset parameters");
        self.state.reset_params();
        self.sync_doc();
        self.render_preview()
    }

    /// Apply one of the 100 style tiles (mode plus pinned parameters).
    pub fn apply_tile(&mut self, tile_id: &str) -> GlyphResult<()> {
        let tile = glyph_core::tiles::tile_by_id(tile_id).ok_or_else(|| {
            GlyphError::new(
                codes::UNKNOWN_PARAMETER,
                format!("unknown style tile '{tile_id}'"),
            )
        })?;
        if !tile.tier.is_free() && !self.allow_pro {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                format!(
                    "'{}' is a Pro style; enable Pro effects in Settings",
                    tile.name
                ),
            ));
        }
        let state = State::from_tile(tile)?;
        self.checkpoint("Apply style tile");
        self.state = state;
        self.sync_doc();
        self.render_preview()
    }

    pub fn set_post_param_live(
        &mut self,
        key: &str,
        name: &str,
        value: glyph_core::Value,
    ) -> GlyphResult<()> {
        let spec =
            glyph_effects::effect_spec(key).ok_or_else(|| GlyphError::unknown_parameter(key))?;
        if spec.pro && !self.allow_pro {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                format!("'{}' is a Pro effect", spec.label),
            ));
        }
        let mut post = self.post.clone();
        post.set_param(key, name, value)?;
        self.post = post;
        self.sync_doc();
        self.render_preview()
    }

    pub fn set_grade_live(&mut self, grade: glyph_effects::grade::Grade) -> GlyphResult<()> {
        if let Some(levels) = &grade.levels {
            levels
                .validate()
                .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        }
        self.grade = grade;
        self.sync_doc();
        self.render_preview()
    }

    pub fn set_text_live(
        &mut self,
        text: Option<glyph_effects::grade::TextLayer>,
    ) -> GlyphResult<()> {
        self.text = text;
        self.sync_doc();
        self.render_preview()
    }

    pub fn set_playhead_live(&mut self, seconds: f32) -> GlyphResult<()> {
        let t = (seconds as f64).clamp(0.0, self.playback.duration_s.max(0.0) as f64);
        self.playback.time = t;
        self.playback.frame = (t * self.playback.fps.max(1.0) as f64).floor() as u32;
        self.sync_doc();
        self.render_preview()
    }

    pub fn toggle_playback(&mut self) {
        self.playback.playing = !self.playback.playing;
    }

    pub fn step_frame(&mut self, delta: i32) -> GlyphResult<()> {
        let fps = self.playback.fps.max(1.0) as f64;
        let next = (self.playback.frame as i64 + delta as i64).max(0) as u32;
        self.playback.frame = next;
        self.playback.time = next as f64 / fps;
        self.sync_doc();
        self.render_preview()
    }

    pub fn cycle_workspace(&mut self, forward: bool) -> GlyphResult<()> {
        let next = match (self.workspace, forward) {
            (Workspace::Studio, true) | (Workspace::Media, false) => Workspace::Flow,
            (Workspace::Flow, true) | (Workspace::Studio, false) => Workspace::Media,
            (Workspace::Media, true) | (Workspace::Flow, false) => Workspace::Studio,
        };
        self.set_workspace(next)
    }

    // ---- flow graph editing --------------------------------------------------

    pub fn add_flow_node(&mut self, kind: &str, x: f32, y: f32) -> GlyphResult<String> {
        let id = self.flow.add_node(kind, x, y)?;
        self.flow.select(std::slice::from_ref(&id));
        self.checkpoint("Add flow node");
        self.sync_doc();
        self.flow_error = None;
        Ok(id)
    }

    pub fn connect_flow(
        &mut self,
        from_node: &str,
        from_socket: &str,
        to_node: &str,
        to_socket: &str,
    ) -> GlyphResult<()> {
        let from = glyph_flow::Port {
            node: from_node.to_string(),
            socket: from_socket.to_string(),
        };
        let to = glyph_flow::Port {
            node: to_node.to_string(),
            socket: to_socket.to_string(),
        };
        self.flow.connect(&from, &to)?;
        self.checkpoint("Connect nodes");
        self.sync_doc();
        self.flow_error = None;
        Ok(())
    }

    pub fn disconnect_flow(
        &mut self,
        from_node: &str,
        from_socket: &str,
        to_node: &str,
        to_socket: &str,
    ) -> bool {
        let from = glyph_flow::Port {
            node: from_node.to_string(),
            socket: from_socket.to_string(),
        };
        let to = glyph_flow::Port {
            node: to_node.to_string(),
            socket: to_socket.to_string(),
        };
        let ok = self.flow.disconnect(&from, &to);
        if ok {
            self.checkpoint("Disconnect nodes");
            self.sync_doc();
        }
        ok
    }

    pub fn remove_flow_node(&mut self, id: &str) -> bool {
        let ok = self.flow.remove_node(id);
        if ok {
            self.flow.view.selected.retain(|s| s != id);
            self.checkpoint("Delete node");
            self.sync_doc();
        }
        ok
    }

    pub fn duplicate_flow_node(&mut self, id: &str) -> GlyphResult<String> {
        let new_id = self.flow.duplicate_node(id)?;
        self.flow.select(std::slice::from_ref(&new_id));
        self.checkpoint("Duplicate node");
        self.sync_doc();
        Ok(new_id)
    }

    pub fn move_flow_node_live(&mut self, id: &str, x: f32, y: f32) -> GlyphResult<()> {
        self.flow.move_node(id, x, y)
    }

    pub fn select_flow_node(&mut self, id: Option<&str>) {
        match id {
            Some(id) => self.flow.select(&[id.to_string()]),
            None => self.flow.select(&[]),
        }
    }

    pub fn set_flow_param_live(
        &mut self,
        id: &str,
        key: &str,
        value: glyph_core::Value,
    ) -> GlyphResult<()> {
        let json = serde_json::to_value(&value)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, format!("{e}")))?;
        self.flow.set_param(id, key, json)?;
        Ok(())
    }

    /// Toggle bypass on a node and persist the graph in the document.
    pub fn toggle_flow_bypass(&mut self, id: &str) -> bool {
        let Some(node) = self.flow.node_mut(id) else {
            return false;
        };
        node.bypass = !node.bypass;
        let bypass = node.bypass;
        self.checkpoint("Toggle bypass");
        self.sync_doc();
        bypass
    }

    pub fn set_flow_view(&mut self, x: f32, y: f32, zoom: f32) {
        self.flow.view.x = x;
        self.flow.view.y = y;
        self.flow.view.zoom = zoom.clamp(0.25, 3.0);
    }

    // ---- media workspace -----------------------------------------------------

    /// Open a video into the Media workspace: probe, seek to 0 and decode the
    /// first frame. The file is also stored as the project's embedded video.
    pub fn open_video_session(&mut self, path: &Path, now_ms: u64) -> GlyphResult<()> {
        let info = glyph_media::video::probe(path)?;
        let playback = glyph_media::player::Playback::new(info.clone());
        self.video_path = Some(path.to_path_buf());
        self.video_info = Some(info);
        self.video_playback = Some(playback);
        self.video_frame = None;
        self.video_decoded_frame = None;
        self.video_error = None;
        self.video_last_tick_ms = now_ms;
        match glyph_media::video::decode_frame(path, 0.0) {
            Ok(frame) => {
                self.video_frame = Some(Arc::new(frame));
                self.video_decoded_frame = Some(0);
            }
            Err(e) => {
                self.video_error = Some(format!("{}: {}", e.code, e.message));
            }
        }
        self.jump_to_media(now_ms)
    }

    fn jump_to_media(&mut self, now_ms: u64) -> GlyphResult<()> {
        self.video_last_tick_ms = now_ms;
        self.set_workspace(Workspace::Media)?;
        Ok(())
    }

    pub fn video_toggle_play(&mut self) {
        if let Some(p) = self.video_playback.as_mut() {
            p.toggle();
            self.video_last_tick_ms = now_ms();
        }
    }

    pub fn video_pause(&mut self) {
        if let Some(p) = self.video_playback.as_mut() {
            p.pause();
        }
    }

    pub fn video_set_speed(&mut self, speed: f32) -> GlyphResult<()> {
        let p = self
            .video_playback
            .as_mut()
            .ok_or_else(|| GlyphError::new(codes::INVALID_PARAMETER, "no video is open"))?;
        p.set_speed(speed)
    }

    fn decode_video_frame_at_current(&mut self) {
        let (Some(path), Some(p)) = (self.video_path.clone(), self.video_playback.as_ref()) else {
            return;
        };
        let frame = p.current_frame();
        if self.video_decoded_frame == Some(frame) && self.video_frame.is_some() {
            return;
        }
        match glyph_media::video::decode_frame(&path, p.time) {
            Ok(bitmap) => {
                self.video_frame = Some(Arc::new(bitmap));
                self.video_decoded_frame = Some(frame);
                self.video_error = None;
            }
            Err(e) => {
                self.video_error = Some(format!("{}: {}", e.code, e.message));
            }
        }
    }

    /// Seek the media playhead to `time` seconds and decode that frame.
    pub fn video_seek(&mut self, time: f64) {
        if let Some(p) = self.video_playback.as_mut() {
            p.seek(time);
            self.decode_video_frame_at_current();
        }
    }

    pub fn video_seek_playhead_only(&mut self, time: f64) {
        if let Some(p) = self.video_playback.as_mut() {
            p.seek(time);
        }
    }

    pub fn video_step(&mut self, delta: i32) {
        if let Some(p) = self.video_playback.as_mut() {
            p.step(delta);
        }
        self.decode_video_frame_at_current();
    }

    /// Advance playback by wall-clock time and decode a new frame when the
    /// frame index changes. Call once per UI tick.
    pub fn video_tick(&mut self, now_ms: u64) {
        let Some(p) = self.video_playback.as_mut() else {
            return;
        };
        let dt = now_ms.saturating_sub(self.video_last_tick_ms) as f64 / 1000.0;
        let dt = if dt > 0.25 || dt == 0.0 { 0.0 } else { dt };
        self.video_last_tick_ms = now_ms;
        if p.advance(dt) {
            self.decode_video_frame_at_current();
        }
    }

    pub fn video_current_time(&self) -> f64 {
        self.video_playback.as_ref().map(|p| p.time).unwrap_or(0.0)
    }

    pub fn video_is_playing(&self) -> bool {
        self.video_playback
            .as_ref()
            .map(|p| p.playing)
            .unwrap_or(false)
    }

    pub fn export_progress(&self) -> Option<Progress> {
        match &self.export {
            ExportState::Running { progress, .. } => progress.lock().ok().map(|p| p.clone()),
            _ => None,
        }
    }
}
