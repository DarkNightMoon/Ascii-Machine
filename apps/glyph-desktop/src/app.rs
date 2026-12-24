//! Root GPUI view: window chrome, keyboard routing, overlays and shared
//! state. Workspace bodies live in `studio.rs`, `flow.rs` and `media.rs`.

use crate::render_image::ImageCache;
use crate::theme::{c, ca, radius, space, text_size, Theme};
use crate::widgets::*;
use glyph_core::Value;
use glyph_export::{ExportOptions, Format};
use glyph_gpui_bridge::shortcuts::{Command, Shortcut};
use glyph_gpui_bridge::{App as Ctl, ExportState, ToastLevel, Workspace};
use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, ClickEvent, Context, ExternalPaths, FocusHandle, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Render,
    ScrollDelta, ScrollEvent, SharedString, Window,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum InputTarget {
    Palette,
    Search,
    Path(PathKind),
    Shortcut { cmd_id: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum PathKind {
    OpenImage,
    OpenVideo,
    OpenProject,
    SaveProject,
    RecipeName,
    GenDirection,
    TextContent,
    ExportPath,
    FlowParam { node: String, key: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    None,
    Settings,
    Export,
    Path(PathKind),
    Shortcuts,
    Palette,
}

#[derive(Clone, Debug)]
pub enum Drag {
    Param {
        key: String,
        min: f32,
        max: f32,
    },
    PostParam {
        effect: String,
        param: String,
        min: f32,
        max: f32,
    },
    Grade {
        field: u8,
        min: f32,
        max: f32,
    },
    TextSize {
        min: f32,
        max: f32,
    },
    Crop {
        field: u8,
    },
    StudioScrub {
        track_x: f32,
        width: f32,
    },
    StudioPan {
        start_x: f32,
        start_y: f32,
        pan_x: f32,
        pan_y: f32,
    },
    CompareSplit,
    FlowNode {
        id: String,
        last_x: f32,
        last_y: f32,
        moved: bool,
    },
    FlowPan {
        start_x: f32,
        start_y: f32,
        view_x: f32,
        view_y: f32,
    },
    MediaScrub {
        width: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftTab {
    Styles,
    Recipes,
    Generate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightTab {
    Style,
    Effects,
    Grade,
    Text,
    Crop,
}

#[derive(Clone, Debug)]
pub struct ExportDraft {
    pub format: Format,
    pub path: String,
    pub scale: f32,
    pub fps: f32,
    pub duration: f32,
    pub quality: u8,
    pub audio: bool,
}

pub struct GlyphApp {
    pub ctl: Ctl,
    pub focus: FocusHandle,
    pub theme: Theme,
    pub input_focus: Option<InputTarget>,
    pub input_buf: String,
    pub overlay: Overlay,
    pub drag: Option<Drag>,
    pub palette_index: usize,
    pub left_tab: LeftTab,
    pub right_tab: RightTab,
    pub left_query: String,
    pub selected_effect: Option<String>,
    pub export: ExportDraft,
    pub flow_wire: Option<(String, String)>,
    pub flow_show_preview: bool,
    pub media_scrub: f64,
    pub last_tick: u64,
    pub hover_hint: Option<String>,
    pub studio_cache: ImageCache,
    pub compare_cache: ImageCache,
    pub media_cache: ImageCache,
    pub flow_cache: ImageCache,
    pub last_viewport_h: f32,
    pub smoke: Option<SmokeOptions>,
    pub smoke_export_to: Option<PathBuf>,
    pub smoke_elapsed_ms: u64,
    pub selected_category: Option<glyph_core::Category>,
    pub selected_tile: Option<String>,
    pub gen_aspect: String,
    pub gen_strength: f32,
    pub selected_gen_preset: String,
    pub last_viewport_w: f32,
}

#[derive(Clone, Debug)]
pub struct SmokeOptions {
    pub quit_after_ms: u64,
    pub open_image: Option<PathBuf>,
    pub open_video: Option<PathBuf>,
    pub export_to: Option<PathBuf>,
    pub runs_flow: bool,
    pub gpu_post: bool,
}

impl Default for SmokeOptions {
    fn default() -> Self {
        Self {
            quit_after_ms: 2000,
            open_image: None,
            open_video: None,
            export_to: None,
            runs_flow: false,
            gpu_post: false,
        }
    }
}

impl GlyphApp {
    pub fn new(mut ctl: Ctl, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let warning = ctl.load_settings();
        if let Some(w) = warning {
            ctl.toast(ToastLevel::Warning, w);
        }
        let theme = Theme::for_dark(ctl.theme_dark);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let gamma = ctl.doc.export.format.clone();
        let format = Format::from_id(&gamma).unwrap_or(Format::Png);
        let path = ctl
            .store
            .data_dir
            .join("exports")
            .join(format!("glyph-export.{}", format.extension()));
        let export = ExportDraft {
            format,
            path: path.display().to_string(),
            scale: ctl.doc.export.scale,
            fps: ctl.doc.export.fps,
            duration: ctl.playback.duration_s,
            quality: 90,
            audio: false,
        };
        let mut app = Self {
            ctl,
            focus,
            theme,
            input_focus: None,
            input_buf: String::new(),
            overlay: Overlay::None,
            drag: None,
            palette_index: 0,
            left_tab: LeftTab::Styles,
            right_tab: RightTab::Style,
            left_query: String::new(),
            selected_effect: None,
            export,
            flow_wire: None,
            flow_show_preview: true,
            media_scrub: 0.0,
            last_tick: glyph_gpui_bridge::now_ms(),
            hover_hint: None,
            studio_cache: ImageCache::new(),
            compare_cache: ImageCache::new(),
            media_cache: ImageCache::new(),
            flow_cache: ImageCache::new(),
            last_viewport_h: 900.0,
            smoke: None,
            smoke_export_to: None,
            smoke_elapsed_ms: 0,
            selected_category: None,
            selected_tile: None,
            gen_aspect: "16:9".to_string(),
            gen_strength: 0.65,
            selected_gen_preset: glyph_presets::generative::GEN_PRESETS
                .first()
                .map(|p| p.id.to_string())
                .unwrap_or_default(),
            last_viewport_w: 1440.0,
        };
        if app.ctl.startup_recovery(glyph_gpui_bridge::now_ms()) {
            app.ctl.toast(
                ToastLevel::Info,
                "Autosaved project found after an unexpected exit",
            );
        }
        app.start_ticker(cx);
        app
    }

    pub fn start_ticker(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                break;
            }
        })
        .detach();
    }

    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let now = glyph_gpui_bridge::now_ms();
        let dt = now.saturating_sub(self.last_tick);
        self.last_tick = now;
        let mut dirty = false;
        if self.ctl.workspace == Workspace::Studio && self.ctl.playback.playing {
            let pb = &mut self.ctl.playback;
            let dur = pb.duration_s as f64;
            pb.time += dt as f64 / 1000.0;
            if pb.time >= dur {
                if pb.loop_on && dur > 0.0 {
                    pb.time %= dur;
                } else {
                    pb.time = dur;
                    pb.playing = false;
                }
            }
            pb.frame = (pb.time * pb.fps.max(1.0) as f64).floor() as u32;
            let _ = self.ctl.render_preview();
            dirty = true;
        }
        if self.ctl.workspace == Workspace::Media {
            self.ctl.video_tick(now);
            self.sync_media_scrub();
            dirty = true;
        }
        let _ = self.ctl.tick(now);
        self.theme = Theme::for_dark(self.ctl.theme_dark);
        self.poll_export();
        if dirty {
            cx.notify();
        }
        if let Some(smoke) = self.smoke.clone() {
            self.smoke_elapsed_ms += dt;
            if self.smoke_elapsed_ms >= smoke.quit_after_ms {
                let _ = self.ctl.save_settings();
                if let Some(dest) = &smoke.export_to {
                    self.export_now(dest.clone(), cx);
                    self.smoke_export_to = Some(dest.clone());
                    self.smoke = None;
                    if matches!(self.ctl.export, ExportState::Idle) {
                        println!("GLYPH_SMOKE_EXPORT_FAILED export did not start");
                        cx.quit();
                    }
                    return;
                }
                println!(
                    "GLYPH_SMOKE_OK workspace={:?} preview={} media={} flow_nodes={} flow_eval={} flow_preview={}",
                    self.ctl.workspace,
                    self.ctl.preview.is_some(),
                    self.ctl.video_frame.is_some(),
                    self.ctl.flow.nodes.len(),
                    self.ctl.flow_evaluated,
                    self.ctl.flow_preview.is_some()
                );
                cx.quit();
            }
        }
        if let Some(dest) = self.smoke_export_to.clone() {
            match &self.ctl.export {
                ExportState::Done { bytes, .. } => {
                    println!(
                        "GLYPH_SMOKE_EXPORT_OK path={} bytes={}",
                        dest.display(),
                        bytes
                    );
                    cx.quit();
                }
                ExportState::Failed { message, .. } => {
                    println!("GLYPH_SMOKE_EXPORT_FAILED {}", message);
                    cx.quit();
                }
                ExportState::Cancelled => {
                    println!("GLYPH_SMOKE_EXPORT_CANCELLED");
                    cx.quit();
                }
                _ => {}
            }
        }
    }

    fn poll_export(&mut self) {
        let _ = self.ctl.poll_export();
    }

    // ---- command routing -----------------------------------------------------

    pub fn run_command(&mut self, cmd: Command, _window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Command::OpenProject => {
                self.open_path_dialog(PathKind::OpenProject, "", cx);
                return;
            }
            Command::SaveProject => {
                if self.ctl.path.is_none() {
                    self.open_path_dialog(PathKind::SaveProject, &self.default_project_path(), cx);
                } else if let Some(p) = self.ctl.path.clone() {
                    let res = self.ctl.save_to(&p);
                    self.report(res, cx);
                }
                cx.notify();
                return;
            }
            Command::SaveProjectAs => {
                self.open_path_dialog(PathKind::SaveProject, &self.default_project_path(), cx);
                cx.notify();
                return;
            }
            Command::ImportImage => {
                self.pick_file(PathKind::OpenImage, cx);
                return;
            }
            Command::ImportVideo => {
                self.pick_file(PathKind::OpenVideo, cx);
                return;
            }
            Command::Export => {
                self.open_export_sheet(cx);
                cx.notify();
                return;
            }
            Command::QuickExport => {
                let dest = PathBuf::from(&self.export.path);
                self.export_now(dest, cx);
                return;
            }
            Command::CommandPalette => {
                self.open_palette(cx);
                return;
            }
            Command::HelpShortcuts => {
                self.overlay = Overlay::Shortcuts;
                self.input_focus = None;
                cx.notify();
                return;
            }
            Command::FitView => {
                self.ctl.zoom = 1.0;
                let _ = self.ctl.save_settings();
            }
            Command::ZoomIn => {
                let _ = self.ctl.set_zoom(self.ctl.zoom * 1.1);
            }
            Command::ZoomOut => {
                let _ = self.ctl.set_zoom(self.ctl.zoom / 1.1);
            }
            Command::Zoom100 => {
                let _ = self.ctl.set_zoom(1.0);
            }
            Command::PlayPause => {
                if self.ctl.workspace == Workspace::Media {
                    self.ctl.video_toggle_play();
                } else {
                    self.ctl.toggle_playback();
                }
            }
            Command::PrevFrame => {
                let _ = self.ctl.step_frame(-1);
            }
            Command::NextFrame => {
                let _ = self.ctl.step_frame(1);
            }
            Command::ToggleTheme => {
                let _ = self.ctl.toggle_theme();
                self.theme = Theme::for_dark(self.ctl.theme_dark);
            }
            Command::RandomizeSeed => {
                self.ctl.randomize_seed();
            }
            Command::DuplicateNode => {
                if let Some(id) = self.ctl.flow.view.selected.first().cloned() {
                    let res = self.ctl.duplicate_flow_node(&id);
                    self.report(res.map(|_| ()), cx);
                }
            }
            Command::DeleteSelection => {
                if self.ctl.workspace == Workspace::Flow {
                    let sel = self.ctl.flow.view.selected.clone();
                    for id in &sel {
                        self.ctl.remove_flow_node(id);
                    }
                    self.flow_wire = None;
                }
            }
            Command::StudioWorkspace => {
                let _ = self.ctl.set_workspace(Workspace::Studio);
            }
            Command::FlowWorkspace => {
                let _ = self.ctl.set_workspace(Workspace::Flow);
            }
            Command::MediaWorkspace => {
                let _ = self.ctl.set_workspace(Workspace::Media);
            }
            Command::ToggleLeftPanel => {
                let _ = self.ctl.toggle_left_panel();
            }
            Command::ToggleRightPanel => {
                let _ = self.ctl.toggle_right_panel();
            }
            Command::OrganiseGraph => {
                self.organise_flow();
            }
            _ => {
                let changed = self.ctl.dispatch(cmd);
                if changed {
                    self.after_dispatch(cmd, cx);
                }
                cx.notify();
                return;
            }
        }
        cx.notify();
    }

    pub fn after_dispatch(&mut self, cmd: Command, cx: &mut Context<Self>) {
        self.theme = Theme::for_dark(self.ctl.theme_dark);
        match cmd {
            Command::ToggleLeftPanel | Command::ToggleRightPanel | Command::ToggleTheme => {
                let _ = self.ctl.save_settings();
            }
            Command::NewProject => {
                self.flow_wire = None;
                self.studio_cache.clear();
            }
            _ => {}
        }
        cx.notify();
    }

    pub(crate) fn report<T>(&mut self, res: glyph_core::GlyphResult<T>, cx: &mut Context<Self>) {
        if let Err(e) = res {
            self.ctl.error(&e);
        }
        self.theme = Theme::for_dark(self.ctl.theme_dark);
        cx.notify();
    }

    pub fn open_palette(&mut self, cx: &mut Context<Self>) {
        self.overlay = Overlay::Palette;
        self.input_focus = Some(InputTarget::Palette);
        self.input_buf.clear();
        self.palette_index = 0;
        let _ = cx;
    }

    pub fn open_export_sheet(&mut self, cx: &mut Context<Self>) {
        let format = Format::from_id(&self.ctl.doc.export.format).unwrap_or(Format::Png);
        self.export.format = format;
        let path = PathBuf::from(&self.export.path);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("glyph-export")
            .to_string();
        let dir = path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.ctl.store.data_dir.join("exports"));
        self.export.path = dir
            .join(format!("{stem}.{}", format.extension()))
            .display()
            .to_string();
        self.export.scale = self.ctl.doc.export.scale;
        self.export.fps = self.ctl.doc.export.fps;
        self.export.duration = self.ctl.playback.duration_s;
        self.overlay = Overlay::Export;
        self.input_focus = None;
        let _ = cx;
    }

    pub fn open_video_export_sheet(&mut self) {
        let info = self.ctl.video_info.clone();
        let source: Option<PathBuf> = self
            .ctl
            .video_path
            .clone()
            .or_else(|| info.as_ref().map(|i| PathBuf::from(&i.path)));
        let (duration, fps, has_audio) = match &info {
            Some(i) => (i.duration as f32, i.fps, i.audio.is_some()),
            None => (self.ctl.playback.duration_s, 24.0, false),
        };
        let stem = source
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(|s| format!("{s}-glyph"))
            .unwrap_or_else(|| "glyph-export".to_string());
        let dir = source
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.ctl.store.data_dir.join("exports"));
        self.export.format = Format::Mp4;
        self.export.path = dir
            .join(format!("{stem}.{}", Format::Mp4.extension()))
            .display()
            .to_string();
        self.export.scale = self.ctl.doc.export.scale.max(1.0);
        self.export.fps = if fps.is_finite() && fps > 0.0 {
            fps
        } else {
            24.0
        };
        self.export.duration = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            1.0
        };
        self.export.quality = 90;
        self.export.audio = has_audio;
        self.overlay = Overlay::Export;
        self.input_focus = None;
    }

    pub fn export_now(&mut self, dest: PathBuf, cx: &mut Context<Self>) {
        let format = format_from_path(&dest).unwrap_or(self.export.format);
        self.export.format = format;
        let opts = ExportOptions {
            format,
            scale: self.export.scale,
            fps: self.export.fps,
            duration_s: self.export.duration,
            loop_on: true,
            quality: self.export.quality,
            transparent: false,
            audio_source: if self.export.audio {
                self.ctl.video_path.clone()
            } else {
                None
            },
            crop: self.ctl.doc.crop,
        };
        if let Some(dir) = dest.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let res = self.ctl.start_export(opts, dest.clone());
        match res {
            Ok(()) => {
                self.ctl
                    .toast(ToastLevel::Info, format!("Exporting to {}", dest.display()));
                let _ = self.ctl.update_settings(|s| {
                    s.export_format = self.export.format.id().to_string();
                    s.export_scale = self.export.scale;
                    s.export_fps = self.export.fps;
                    s.export_destination = dest.display().to_string();
                });
            }
            Err(e) => self.ctl.error(&e),
        }
        cx.notify();
    }

    pub fn default_project_path(&self) -> String {
        let base = self.ctl.store.data_dir.join("projects");
        let _ = std::fs::create_dir_all(&base);
        base.join("untitled.glyphproj").display().to_string()
    }

    // ---- path and file handling ---------------------------------------------

    pub fn open_path_dialog(&mut self, kind: PathKind, initial: &str, cx: &mut Context<Self>) {
        self.overlay = Overlay::Path(kind.clone());
        self.input_focus = Some(InputTarget::Path(kind.clone()));
        self.input_buf = initial.to_string();
        self.ctl.dialog = None;
        cx.notify();
    }

    pub fn pick_file(&mut self, kind: PathKind, cx: &mut Context<Self>) {
        let prompt = match kind {
            PathKind::OpenVideo => "Open video",
            PathKind::OpenProject => "Open project",
            _ => "Open image",
        };
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(gpui::SharedString::from(prompt.to_string())),
        });
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        this.open_path(kind, &path, cx);
                    });
                }
            }
            _ => {
                let _ = this.update(cx, |this, cx| {
                    this.open_path_dialog(kind.clone(), "", cx);
                    this.ctl
                        .toast(ToastLevel::Info, "Enter a file path to open");
                });
            }
        })
        .detach();
    }

    pub fn open_path(&mut self, kind: PathKind, path: &Path, cx: &mut Context<Self>) {
        let result: glyph_core::GlyphResult<()> = match kind {
            PathKind::OpenImage => {
                let res = self.ctl.import_image_file(path);
                if res.is_ok() {
                    let dir = path
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    let _ = self.ctl.update_settings(|s| s.last_import_dir = dir);
                }
                res
            }
            PathKind::OpenVideo => {
                let res = self.ctl.import_video_file(path).and_then(|_| {
                    self.ctl
                        .open_video_session(path, glyph_gpui_bridge::now_ms())
                });
                if res.is_ok() {
                    let dir = path
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    let _ = self.ctl.update_settings(|s| s.last_import_dir = dir);
                }
                res
            }
            PathKind::OpenProject => self.ctl.open_path(path),
            PathKind::SaveProject => self.ctl.save_to(path),
            _ => Ok(()),
        };
        match result {
            Ok(()) => {
                self.overlay = Overlay::None;
                self.input_focus = None;
                self.input_buf.clear();
                self.ctl
                    .toast(ToastLevel::Success, format!("Loaded {}", path.display()));
                self.studio_cache.clear();
                self.media_cache.clear();
            }
            Err(e) => self.ctl.error(&e),
        }
        self.theme = Theme::for_dark(self.ctl.theme_dark);
        cx.notify();
    }

    // ---- keyboard ------------------------------------------------------------

    pub fn on_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &ev.keystroke;
        let key = keystroke.key.to_lowercase();
        let ctrl = keystroke.modifiers.control;
        let shift = keystroke.modifiers.shift;
        let alt = keystroke.modifiers.alt;

        if key == "escape" {
            if matches!(self.input_focus, Some(InputTarget::Shortcut { .. })) {
                self.input_focus = None;
                self.input_buf.clear();
                cx.notify();
                return;
            }
            if self.overlay != Overlay::None || self.ctl.dialog.is_some() {
                self.overlay = Overlay::None;
                self.input_focus = None;
                self.input_buf.clear();
                self.flow_wire = None;
                self.ctl.dialog = None;
                cx.notify();
                return;
            }
            if self.input_focus.is_some() {
                self.input_focus = None;
                self.input_buf.clear();
                cx.notify();
                return;
            }
        }

        if let Some(target) = self.input_focus.clone() {
            if target == InputTarget::Palette {
                let matches = self.ctl.shortcuts.palette_matches(&self.input_buf);
                match key.as_str() {
                    "enter" => {
                        if let Some(cmd) = matches.get(self.palette_index).copied() {
                            self.overlay = Overlay::None;
                            self.input_focus = None;
                            self.input_buf.clear();
                            self.run_command(cmd, window, cx);
                        }
                        return;
                    }
                    "down" => {
                        if !matches.is_empty() {
                            self.palette_index = (self.palette_index + 1).min(matches.len() - 1);
                        }
                        cx.notify();
                        return;
                    }
                    "up" => {
                        self.palette_index = self.palette_index.saturating_sub(1);
                        cx.notify();
                        return;
                    }
                    "backspace" => {
                        self.input_buf.pop();
                        self.palette_index = 0;
                        cx.notify();
                        return;
                    }
                    "space" if !ctrl && !alt => {
                        self.input_buf.push(' ');
                        self.palette_index = 0;
                        cx.notify();
                        return;
                    }
                    _ => {}
                }
                if !ctrl && !alt {
                    if let Some(ch) = keystroke.key_char.as_ref().or_else(|| {
                        if keystroke.key.chars().count() == 1 {
                            Some(&keystroke.key)
                        } else {
                            None
                        }
                    }) {
                        self.input_buf.push_str(ch);
                        self.palette_index = 0;
                        cx.notify();
                        return;
                    }
                }
            } else if let InputTarget::Shortcut { .. } = target {
                match key.as_str() {
                    "enter" => {
                        self.submit_input(target, window, cx);
                        return;
                    }
                    "backspace" | "delete" => {
                        self.input_buf.pop();
                        cx.notify();
                        return;
                    }
                    "control" | "shift" | "alt" | "meta" | "cmd" | "super" | "function" => return,
                    _ => {}
                }
                let sc = Shortcut::from_event(ctrl, shift, alt, &key);
                self.input_buf = sc.display();
                cx.notify();
                return;
            } else {
                match key.as_str() {
                    "enter" => {
                        self.submit_input(target, window, cx);
                        return;
                    }
                    "backspace" => {
                        self.input_buf.pop();
                        cx.notify();
                        return;
                    }
                    "space" if !ctrl && !alt => {
                        self.input_buf.push(' ');
                        cx.notify();
                        return;
                    }
                    _ => {}
                }
                if !ctrl && !alt {
                    if let Some(ch) = keystroke.key_char.as_ref().or_else(|| {
                        if keystroke.key.chars().count() == 1 {
                            Some(&keystroke.key)
                        } else {
                            None
                        }
                    }) {
                        self.input_buf.push_str(ch);
                        cx.notify();
                        return;
                    }
                }
                if !(key.starts_with('f') && key.len() <= 3)
                    && !matches!(
                        key.as_str(),
                        "delete" | "tab" | "left" | "right" | "up" | "down" | "home" | "end"
                    )
                {
                    if ctrl || alt {
                        // Allow global shortcuts to pass through text fields.
                    } else {
                        return;
                    }
                }
            }
        }

        let sc = Shortcut::from_event(ctrl, shift, alt, &key);
        if let Some(cmd) = self.ctl.shortcuts.resolve(&sc) {
            if self.input_focus.is_none() || ctrl {
                self.run_command(cmd, window, cx);
                return;
            }
        }
        if self.input_focus.is_none() {
            match key.as_str() {
                "delete" | "backspace" => {
                    if self.ctl.workspace == Workspace::Flow {
                        let sel = self.ctl.flow.view.selected.clone();
                        for id in &sel {
                            self.ctl.remove_flow_node(id);
                        }
                        self.flow_wire = None;
                        cx.notify();
                    }
                }
                "enter" if self.ctl.workspace == Workspace::Flow => {
                    self.run_flow(cx);
                }
                _ => {}
            }
        }
    }

    pub fn submit_input(
        &mut self,
        target: InputTarget,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let buf = self.input_buf.trim().to_string();
        match target {
            InputTarget::Palette => {}
            InputTarget::Search => {
                self.input_focus = None;
            }
            InputTarget::Path(kind) => match kind {
                PathKind::RecipeName => {
                    if buf.is_empty() {
                        self.ctl.toast(ToastLevel::Warning, "Enter a recipe name");
                    } else {
                        let recipe = glyph_presets::Recipe::from_state(
                            self.ctl.state.mode,
                            &self.ctl.state,
                            &self.ctl.post,
                            &self.ctl.grade,
                            self.ctl.text.as_ref(),
                        );
                        let library = glyph_presets::Library::new(self.ctl.store.data_dir.clone());
                        match library.save_user(&recipe, Some(&buf)) {
                            Ok(id) => {
                                self.ctl
                                    .toast(ToastLevel::Success, format!("Saved recipe '{id}'"));
                                self.overlay = Overlay::None;
                                self.input_focus = None;
                            }
                            Err(e) => self.ctl.error(&e),
                        }
                    }
                }
                PathKind::GenDirection => {
                    self.input_focus = None;
                    self.input_buf = buf;
                    self.ctl_generate(cx);
                    return;
                }
                PathKind::TextContent => {
                    let mut layer = self.ctl.text.clone().unwrap_or_else(new_text_layer);
                    layer.text = buf;
                    let res = self.ctl.set_text_live(Some(layer));
                    self.report(res, cx);
                    self.input_focus = None;
                }
                PathKind::FlowParam { node, key } => {
                    let val = Value::from(buf.as_str());
                    let res = self.ctl.set_flow_param_live(&node, &key, val);
                    self.report(res, cx);
                    self.input_focus = None;
                    self.ctl_render_flow();
                }
                PathKind::ExportPath => {
                    if buf.is_empty() {
                        self.ctl.toast(ToastLevel::Warning, "Enter an export path");
                    } else {
                        self.export.path = buf;
                        self.overlay = Overlay::Export;
                    }
                    self.input_focus = None;
                }
                other => {
                    self.input_focus = None;
                    if buf.is_empty() {
                        self.ctl.toast(ToastLevel::Warning, "No path entered");
                    } else {
                        self.open_path(other, Path::new(&buf), cx);
                    }
                    return;
                }
            },
            InputTarget::Shortcut { cmd_id } => {
                if let Some(cmd) = Command::ALL.iter().copied().find(|c| c.id() == cmd_id) {
                    let res = self.ctl.rebind_shortcut(cmd, &buf);
                    self.report(res, cx);
                }
                self.input_focus = None;
            }
        }
        cx.notify();
    }

    // ---- pointer handling ----------------------------------------------------

    pub fn on_root_mouse_down(
        &mut self,
        _ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
    }

    pub fn on_root_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let x = ev.position.x.to_f64() as f32;
        let y = ev.position.y.to_f64() as f32;
        let vw = window.viewport_size().width.to_f64() as f32;
        match drag {
            Drag::Param { key, min, max } => {
                let t = self.slider_fraction(vw, x);
                let value = min + (max - min) * t;
                let _ = self.ctl.set_param_live(&key, Value::Num(value as f64));
                cx.notify();
            }
            Drag::PostParam {
                effect,
                param,
                min,
                max,
            } => {
                let t = self.slider_fraction(vw, x);
                let value = min + (max - min) * t;
                let _ = self
                    .ctl
                    .set_post_param_live(&effect, &param, Value::Num(value as f64));
                cx.notify();
            }
            Drag::Grade { field, min, max } => {
                let t = self.slider_fraction(vw, x);
                let value = min + (max - min) * t;
                self.apply_grade_field(field, value, cx);
            }
            Drag::Crop { field } => {
                let t = self.slider_fraction(vw, x);
                self.apply_crop_field(field, t, cx);
            }
            Drag::TextSize { min, max } => {
                let t = self.slider_fraction(vw, x);
                let value = min + (max - min) * t;
                self.apply_text_size(value, cx);
            }
            Drag::StudioScrub { track_x, width } => {
                if width > 1.0 {
                    let dur = self.ctl.playback.duration_s;
                    let t = ((x - track_x) / width).clamp(0.0, 1.0) * dur;
                    let _ = self.ctl.set_playhead_live(t);
                    cx.notify();
                }
            }
            Drag::StudioPan {
                start_x,
                start_y,
                pan_x,
                pan_y,
            } => {
                self.ctl.pan = (pan_x + (x - start_x), pan_y + (y - start_y));
                cx.notify();
            }
            Drag::CompareSplit => {
                let left = if self.ctl.left_panel && !self.ctl.hide_panels {
                    LEFT_W
                } else {
                    0.0
                };
                let right = if self.ctl.right_panel && !self.ctl.hide_panels {
                    RIGHT_W
                } else {
                    0.0
                };
                let w = (vw - left - right).max(1.0);
                self.ctl.compare = ((x - left) / w).clamp(0.0, 1.0);
                let split = self.ctl.compare;
                let _ = self.ctl.update_settings(|s| s.compare_split = split);
                cx.notify();
            }
            Drag::FlowNode {
                id,
                last_x,
                last_y,
                moved,
            } => {
                let zoom = self.ctl.flow.view.zoom.max(0.25);
                let dx = (x - last_x) / zoom;
                let dy = (y - last_y) / zoom;
                if dx != 0.0 || dy != 0.0 {
                    if let Some(node) = self.ctl.flow.node(&id) {
                        let nx = node.x + dx;
                        let ny = node.y + dy;
                        let _ = self.ctl.move_flow_node_live(&id, nx, ny);
                    }
                    self.drag = Some(Drag::FlowNode {
                        id,
                        last_x: x,
                        last_y: y,
                        moved: true,
                    });
                    cx.notify();
                } else if !moved {
                    self.drag = Some(Drag::FlowNode {
                        id,
                        last_x: x,
                        last_y: y,
                        moved,
                    });
                }
            }
            Drag::FlowPan {
                start_x,
                start_y,
                view_x,
                view_y,
            } => {
                self.ctl.set_flow_view(
                    view_x + (x - start_x),
                    view_y + (y - start_y),
                    self.ctl.flow.view.zoom,
                );
                cx.notify();
            }
            Drag::MediaScrub { width } => {
                if width > 1.0 {
                    let dur = self
                        .ctl
                        .video_info
                        .as_ref()
                        .map(|i| i.duration)
                        .unwrap_or(0.0);
                    let t = ((x - self.media_track_x(vw)) / width).clamp(0.0, 1.0) as f64 * dur;
                    self.media_scrub = t;
                    self.ctl.video_seek_playhead_only(t);
                }
            }
        }
    }

    pub fn on_root_mouse_up(
        &mut self,
        _ev: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag.take() else { return };
        match drag {
            Drag::Param { .. }
            | Drag::PostParam { .. }
            | Drag::Grade { .. }
            | Drag::TextSize { .. } => {
                self.ctl.checkpoint_ui("Adjust parameter");
            }
            Drag::Crop { .. } => {
                self.ctl.checkpoint_ui("Crop");
            }
            Drag::FlowNode { ref id, moved, .. } => {
                if moved {
                    let x = self.ctl.flow.node(id).map(|n| n.x).unwrap_or(0.0);
                    let y = self.ctl.flow.node(id).map(|n| n.y).unwrap_or(0.0);
                    self.ctl.checkpoint_ui("Move node");
                    let _ = self.ctl.move_flow_node_live(id, x, y);
                }
            }
            Drag::MediaScrub { .. } => {
                let t = self.media_scrub;
                self.ctl.video_seek(t);
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn on_scroll(&mut self, ev: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.ctl.workspace != Workspace::Flow {
            return;
        }
        let vw = window.viewport_size();
        let vh = vh_f(window);
        let pos = ev.position;
        let left = if self.ctl.left_panel && !self.ctl.hide_panels {
            FLOW_CATALOG_W
        } else {
            0.0
        };
        let right = if self.ctl.right_panel && !self.ctl.hide_panels {
            RIGHT_W
        } else {
            0.0
        };
        let in_canvas = pos.x.to_f64() as f32 >= left
            && pos.x.to_f64() as f32 <= vw.width.to_f64() as f32 - right
            && pos.y.to_f64() as f32 >= TITLEBAR_H
            && pos.y.to_f64() as f32 <= vh - STATUSBAR_H;
        if !in_canvas {
            return;
        }
        let dy = match ev.delta {
            ScrollDelta::Lines(p) => p.y,
            ScrollDelta::Pixels(p) => p.y.to_f64() as f32 / 40.0,
        };
        let zoom = self.ctl.flow.view.zoom;
        let next = (zoom
            * (1.1_f32).powf(dy.signum() * 0.5 + if dy.abs() > 1.0 { dy * 0.1 } else { dy }))
        .clamp(0.25, 3.0);
        self.ctl
            .set_flow_view(self.ctl.flow.view.x, self.ctl.flow.view.y, next);
        cx.notify();
    }

    pub(crate) fn slider_fraction(&self, viewport_width: f32, x: f32) -> f32 {
        let start = slider_track_x(viewport_width);
        ((x - start) / SLIDER_TRACK_W).clamp(0.0, 1.0)
    }

    pub fn media_track_x(&self, _viewport_width: f32) -> f32 {
        let left = if self.ctl.left_panel && !self.ctl.hide_panels {
            LEFT_W
        } else {
            0.0
        };
        left + 24.0
    }

    // ---- workspace helpers ---------------------------------------------------

    pub fn apply_grade_field(&mut self, field: u8, value: f32, cx: &mut Context<Self>) {
        let mut g = self.ctl.grade.clone();
        match field {
            0 => g.saturation = value,
            1 => g.hue = value,
            2 => g.overlay_opacity = value,
            3 => {
                let mut levels = g.levels.clone().unwrap_or_default();
                levels.in_black = value;
                if levels.in_white < levels.in_black + 2.0 {
                    levels.in_white = levels.in_black + 2.0;
                }
                g.levels = Some(levels);
            }
            4 => {
                let mut levels = g.levels.clone().unwrap_or_default();
                levels.in_white = value.max(levels.in_black + 2.0);
                g.levels = Some(levels);
            }
            5 => {
                let mut levels = g.levels.clone().unwrap_or_default();
                levels.gamma = value.max(0.05);
                g.levels = Some(levels);
            }
            _ => {}
        }
        let res = self.ctl.set_grade_live(g);
        self.report(res, cx);
    }

    pub fn apply_text_size(&mut self, size: f32, cx: &mut Context<Self>) {
        let mut layer = self.ctl.text.clone().unwrap_or_else(new_text_layer);
        layer.size = size.max(4.0);
        let res = self.ctl.set_text_live(Some(layer));
        self.report(res, cx);
    }

    pub fn sync_media_scrub(&mut self) {
        self.media_scrub = self.ctl.video_current_time();
    }

    pub fn ctl_render_flow(&mut self) {
        if let Err(e) = self.ctl.run_flow() {
            self.ctl.error(&e);
        }
    }

    pub fn run_flow(&mut self, cx: &mut Context<Self>) {
        self.ctl_render_flow();
        cx.notify();
    }

    pub fn organise_flow(&mut self) {
        let mut nodes = self.ctl.flow.nodes.clone();
        nodes.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.id.cmp(&b.id)));
        for (i, n) in nodes.iter().enumerate() {
            let col = (i % 4) as f32;
            let row = (i / 4) as f32;
            let _ = self
                .ctl
                .move_flow_node_live(&n.id, 60.0 + col * 230.0, 60.0 + row * 190.0);
        }
        self.ctl.checkpoint_ui("Organise graph");
    }

    pub fn ctl_generate(&mut self, cx: &mut Context<Self>) {
        let dir = self.input_buf.clone();
        let res = self.ctl.generate(
            &self.selected_gen_preset,
            self.gen_strength,
            &self.gen_aspect,
            "1K",
            &dir,
            None,
            glyph_gpui_bridge::now_ms(),
        );
        self.report(res, cx);
    }

    pub fn titlebar(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let ws = self.ctl.workspace;
        let title = format!(
            "GLYPH — {}{}",
            self.ctl.doc.meta.name,
            if self.ctl.dirty { " •" } else { "" }
        );
        let export_label = match &self.ctl.export {
            ExportState::Running { progress, .. } => {
                let p = progress.lock().ok().map(|p| p.clone()).unwrap_or_default();
                match p.done.checked_mul(100).and_then(|v| v.checked_div(p.total)) {
                    Some(pct) => format!("Export {pct}%"),
                    None => "Exporting…".to_string(),
                }
            }
            _ => "Export".to_string(),
        };
        let export_running = matches!(self.ctl.export, ExportState::Running { .. });
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(TITLEBAR_H))
            .px(px(space::MD))
            .bg(c(theme.panel_bg))
            .border_b(px(1.0))
            .border_color(c(theme.border))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::MD))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(space::SM))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(radius::MD))
                                    .bg(c(theme.accent))
                                    .text_size(px(text_size::LG))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c(theme.accent_text))
                                    .child("G"),
                            )
                            .child(bold("GLYPH", theme.text, text_size::LG)),
                    )
                    .child(div().w(px(1.0)).h(px(20.0)).bg(c(theme.border)))
                    .child(txt(title, theme.text_muted, text_size::SM))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(space::XXS))
                            .child(tab_button(
                                "ws-studio",
                                theme,
                                "Studio",
                                ws == Workspace::Studio,
                                cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    let _ = this.ctl.set_workspace(Workspace::Studio);
                                    cx.notify();
                                }),
                            ))
                            .child(tab_button(
                                "ws-flow",
                                theme,
                                "Flow",
                                ws == Workspace::Flow,
                                cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    let _ = this.ctl.set_workspace(Workspace::Flow);
                                    cx.notify();
                                }),
                            ))
                            .child(tab_button(
                                "ws-media",
                                theme,
                                "Media",
                                ws == Workspace::Media,
                                cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    let _ = this.ctl.set_workspace(Workspace::Media);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::XS))
                    .child(icon_button(
                        "tb-undo",
                        theme,
                        "↶",
                        false,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.ctl.undo();
                            this.ctl.sync_doc();
                            cx.notify();
                        }),
                    ))
                    .child(icon_button(
                        "tb-redo",
                        theme,
                        "↷",
                        false,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.ctl.redo();
                            this.ctl.sync_doc();
                            cx.notify();
                        }),
                    ))
                    .child(icon_button(
                        "tb-palette",
                        theme,
                        "⌕",
                        false,
                        cx.listener(|this, _: &ClickEvent, _w, cx| this.open_palette(cx)),
                    ))
                    .child(icon_button(
                        "tb-theme",
                        theme,
                        if theme.name == "dark" { "☀" } else { "☾" },
                        false,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            let _ = this.ctl.toggle_theme();
                            this.theme = Theme::for_dark(this.ctl.theme_dark);
                            cx.notify();
                        }),
                    ))
                    .child(icon_button(
                        "tb-settings",
                        theme,
                        "⚙",
                        matches!(self.overlay, Overlay::Settings),
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.overlay = Overlay::Settings;
                            this.input_focus = None;
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        "tb-export",
                        theme,
                        export_label,
                        BtnKind::Primary,
                        cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            if export_running {
                                this.ctl.cancel_export();
                            } else {
                                this.open_export_sheet(cx);
                            }
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    }

    pub fn statusbar(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let mode_label = self.ctl.state.mode.id().to_string();
        let left = format!(
            " {}  ·  {}  ·  zoom {:.0}%",
            self.ctl.status,
            mode_label,
            self.ctl.zoom * 100.0
        );
        let right_text = match &self.ctl.export {
            ExportState::Running { progress, .. } => {
                let p = progress.lock().ok().map(|p| p.clone()).unwrap_or_default();
                if p.total > 0 {
                    format!("{} {}/{}", p.phase, p.done, p.total)
                } else {
                    p.phase.to_string()
                }
            }
            ExportState::Done {
                path,
                bytes,
                elapsed_ms,
            } => format!(
                "{} ({} bytes, {} ms)",
                path.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("export"),
                bytes,
                elapsed_ms
            ),
            ExportState::Failed { message, .. } => format!("Export failed: {message}"),
            ExportState::Cancelled => "Export cancelled".to_string(),
            ExportState::Idle => self.hover_hint.clone().unwrap_or_else(|| {
                if let Some(err) = &self.ctl.render_error {
                    err.clone()
                } else if let Some(err) = &self.ctl.flow_error {
                    err.clone()
                } else {
                    String::new()
                }
            }),
        };
        let right_color = if self.ctl.render_error.is_some()
            || self.ctl.flow_error.is_some()
            || matches!(self.ctl.export, ExportState::Failed { .. })
        {
            theme.danger
        } else {
            theme.text_muted
        };
        let _ = cx;
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(STATUSBAR_H))
            .px(px(space::MD))
            .bg(c(theme.panel_bg))
            .border_t(px(1.0))
            .border_color(c(theme.border))
            .text_size(px(text_size::SM))
            .text_color(c(theme.text_muted))
            .child(
                txt(left, theme.text_muted, text_size::SM)
                    .min_w(px(0.))
                    .overflow_hidden(),
            )
            .child(
                txt(right_text, right_color, text_size::SM)
                    .max_w(px(420.0))
                    .overflow_hidden()
                    .text_color(c(right_color)),
            )
            .into_any_element()
    }

    pub fn toasts(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        for (idx, t) in self.ctl.toasts.iter().rev().take(4).enumerate() {
            let color = match t.level {
                ToastLevel::Info => theme.accent,
                ToastLevel::Success => theme.success,
                ToastLevel::Warning => theme.warning,
                ToastLevel::Error => theme.danger,
            };
            let msg = t.message.clone();
            let code = t
                .code
                .clone()
                .map(|c| format!(" [{c}]"))
                .unwrap_or_default();
            let real_idx = self.ctl.toasts.len() - 1 - idx;
            rows.push(
                div()
                    .id(SharedString::from(format!("toast-{idx}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::SM))
                    .max_w(px(360.0))
                    .px(px(space::MD))
                    .py(px(space::SM))
                    .rounded(px(radius::MD))
                    .bg(c(theme.raised_bg))
                    .border_1()
                    .border_color(c(color))
                    .shadow_lg()
                    .child(div().w(px(3.0)).h(px(18.0)).rounded(px(2.0)).bg(c(color)))
                    .child(txt(format!("{}{}", msg, code), theme.text, text_size::MD).flex_1())
                    .child(
                        div()
                            .id(SharedString::from(format!("toast-x-{idx}")))
                            .cursor_pointer()
                            .text_color(c(theme.text_faint))
                            .child("×")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                this.ctl.dismiss_toast(real_idx);
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }
        div()
            .absolute()
            .right(px(space::LG))
            .bottom(px(STATUSBAR_H + space::MD))
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .children(rows)
            .into_any_element()
    }

    pub fn modal(
        &mut self,
        theme: Theme,
        title: &str,
        body: AnyElement,
        footer: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let _ = cx;
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(ca(theme.overlay, 0xaa))
            .occlude()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(520.0))
                    .max_h(px(600.0))
                    .rounded(px(radius::LG))
                    .bg(c(theme.panel_bg))
                    .border_1()
                    .border_color(c(theme.border_strong))
                    .shadow_xl()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(space::LG))
                            .h(px(46.0))
                            .border_b(px(1.0))
                            .border_color(c(theme.border))
                            .child(bold(title.to_string(), theme.text, text_size::LG))
                            .child(txt("Esc to close", theme.text_faint, text_size::SM)),
                    )
                    .child(
                        div()
                            .id("modal-body")
                            .flex()
                            .flex_col()
                            .p(px(space::LG))
                            .gap(px(space::MD))
                            .overflow_y_scroll()
                            .child(body),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(px(space::SM))
                            .px(px(space::LG))
                            .py(px(space::MD))
                            .border_t(px(1.0))
                            .border_color(c(theme.border))
                            .child(footer),
                    ),
            )
            .into_any_element()
    }
}

pub fn vh_f(window: &Window) -> f32 {
    window.viewport_size().height.to_f64() as f32
}

pub(crate) fn format_from_path(dest: &std::path::Path) -> Option<Format> {
    let ext = dest.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(Format::Png),
        "jpg" | "jpeg" => Some(Format::Jpeg),
        "webp" => Some(Format::Webp),
        "bmp" => Some(Format::Bmp),
        "tif" | "tiff" => Some(Format::Tiff),
        "gif" => Some(Format::Gif),
        "mp4" => Some(Format::Mp4),
        "webm" => Some(Format::Webm),
        _ => None,
    }
}

pub(crate) fn retarget_export_path(path: &str, format: Format) -> String {
    let p = std::path::Path::new(path);
    if p.file_name().is_none() {
        return path.to_string();
    }
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("glyph-export");
    match p.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(dir) => dir
            .join(format!("{stem}.{}", format.extension()))
            .display()
            .to_string(),
        None => format!("{stem}.{}", format.extension()),
    }
}

pub fn new_text_layer() -> glyph_effects::grade::TextLayer {
    glyph_effects::grade::TextLayer {
        text: "GLYPH".to_string(),
        x: 50.0,
        y: 88.0,
        size: 48.0,
        color: "#ffffff".to_string(),
        opacity: 100.0,
        shadow: true,
        bold: true,
        align: "center".to_string(),
    }
}

impl Render for GlyphApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_dark(self.ctl.theme_dark);
        self.theme = theme;
        let title = format!(
            "GLYPH — {}{}",
            self.ctl.doc.meta.name,
            if self.ctl.dirty { " •" } else { "" }
        );
        window.set_window_title(&title);
        let ws = self.ctl.workspace;
        let body: AnyElement = self.render_workspace(ws, window, cx);
        let overlay = self.render_overlay(theme, window, cx);
        let toasts = self.toasts(theme, cx);
        let titlebar = self.titlebar(theme, cx);
        let statusbar = self.statusbar(theme, cx);
        let hover_hint = self.hover_hint.clone();
        let _ = hover_hint;
        div()
            .id("glyph-root")
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_key_down(ev, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.on_root_mouse_down(ev, window, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                this.on_root_mouse_move(ev, window, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, window, cx| {
                    this.on_root_mouse_up(ev, window, cx)
                }),
            )
            .on_scroll(
                cx.listener(|this, ev: &ScrollEvent, window, cx| this.on_scroll(ev, window, cx)),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                if let Some(path) = paths.paths().first().cloned() {
                    this.import_dropped(&path, cx);
                }
            }))
            .can_drop(|paths, _, _| paths.downcast_ref::<ExternalPaths>().is_some())
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .bg(c(theme.window_bg))
            .text_color(c(theme.text))
            .font_family("Segoe UI")
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
            .child(statusbar)
            .child(toasts)
            .child(overlay)
    }
}

impl GlyphApp {
    fn render_workspace(
        &mut self,
        ws: Workspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match ws {
            Workspace::Studio => self.render_studio(window, cx),
            Workspace::Flow => self.render_flow(window, cx),
            Workspace::Media => self.render_media(window, cx),
        }
    }

    pub fn import_dropped(&mut self, path: &Path, cx: &mut Context<Self>) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let kind = match ext.as_str() {
            "mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v" | "gif" => PathKind::OpenVideo,
            "glyphproj" | "json" => PathKind::OpenProject,
            _ => PathKind::OpenImage,
        };
        self.open_path(kind, path, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_path_keeps_directory_and_swaps_extension() {
        assert_eq!(
            retarget_export_path("/tmp/out/render.png", Format::Mp4),
            "/tmp/out/render.mp4"
        );
        assert_eq!(
            retarget_export_path("C:/Users/me/art.png", Format::Webp),
            "C:/Users/me/art.webp"
        );
        assert_eq!(retarget_export_path("bare.png", Format::Jpeg), "bare.jpg");
        assert_eq!(retarget_export_path("", Format::Png), "");
    }

    #[test]
    fn export_retarget_is_idempotent_for_same_format() {
        let once = retarget_export_path("/tmp/shot.png", Format::Png);
        assert_eq!(retarget_export_path(&once, Format::Png), "/tmp/shot.png");
    }

    #[test]
    fn destination_extension_selects_format() {
        use std::path::Path;
        assert_eq!(format_from_path(Path::new("/tmp/a.gif")), Some(Format::Gif));
        assert_eq!(format_from_path(Path::new("/tmp/A.MP4")), Some(Format::Mp4));
        assert_eq!(
            format_from_path(Path::new("/tmp/a.jpeg")),
            Some(Format::Jpeg)
        );
        assert_eq!(
            format_from_path(Path::new("/tmp/a.tiff")),
            Some(Format::Tiff)
        );
        assert_eq!(format_from_path(Path::new("/tmp/noext")), None);
        assert_eq!(format_from_path(Path::new("/tmp/a.xyz")), None);
    }
}
