//! Modal overlays: settings, export sheet, path prompts, shortcut editor,
//! command palette and bridge-raised dialogs (crash recovery, discard).

use crate::app::{retarget_export_path, GlyphApp, InputTarget, Overlay, PathKind};
use crate::theme::{c, radius, space, text_size, Theme};
use crate::widgets::*;
use glyph_export::{validate_options, ExportOptions, Format};
use glyph_gpui_bridge::shortcuts::Command;
use glyph_gpui_bridge::{Dialog, ExportState, ToastLevel, Workspace};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, SharedString};

const STILL_FORMATS: [Format; 5] = [
    Format::Png,
    Format::Jpeg,
    Format::Webp,
    Format::Bmp,
    Format::Tiff,
];
const VIDEO_FORMATS: [Format; 3] = [Format::Gif, Format::Mp4, Format::Webm];

fn format_label(f: Format) -> &'static str {
    match f {
        Format::Png => "PNG",
        Format::Jpeg => "JPEG",
        Format::Webp => "WebP",
        Format::Bmp => "BMP",
        Format::Tiff => "TIFF",
        Format::Gif => "GIF",
        Format::Mp4 => "MP4",
        Format::Webm => "WebM",
    }
}

fn path_title(kind: &PathKind) -> (&'static str, &'static str) {
    match kind {
        PathKind::OpenImage => ("Open image", "Enter the path to an image file"),
        PathKind::OpenVideo => ("Open video", "Enter the path to a video file"),
        PathKind::OpenProject => ("Open project", "Enter the path to a .glyphproj file"),
        PathKind::SaveProject => (
            "Save project as",
            "Enter the destination path for the project",
        ),
        PathKind::RecipeName => ("Save recipe", "Name this recipe"),
        PathKind::GenDirection => ("Generate direction", "Describe what to generate"),
        PathKind::TextContent => ("Add text layer", "Enter the text to render"),
        PathKind::ExportPath => ("Export destination", "Enter the file path for the export"),
        PathKind::FlowParam { .. } => ("Node parameter", "Enter a value for the node parameter"),
    }
}

impl GlyphApp {
    pub fn render_overlay(
        &mut self,
        theme: Theme,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(dialog) = self.ctl.dialog.clone() {
            match dialog {
                Dialog::ExportSheet => {
                    self.ctl.dialog = None;
                    self.open_export_sheet(cx);
                }
                Dialog::Shortcuts => {
                    self.ctl.dialog = None;
                    self.overlay = Overlay::Shortcuts;
                    self.input_focus = None;
                }
                Dialog::Recover { name, path } => {
                    return self.render_recovery(theme, &name, path.as_deref(), cx)
                }
                Dialog::ConfirmDiscard => return self.render_confirm_discard(theme, cx),
            }
        }
        match self.overlay.clone() {
            Overlay::None => div().into_any_element(),
            Overlay::Settings => self.render_settings(theme, cx),
            Overlay::Export => self.render_export(theme, cx),
            Overlay::Path(kind) => self.render_path(theme, &kind, cx),
            Overlay::Shortcuts => self.render_shortcuts(theme, cx),
            Overlay::Palette => self.render_palette(theme, cx),
        }
    }

    fn close_overlay(&mut self, cx: &mut Context<Self>) {
        self.overlay = Overlay::None;
        self.input_focus = None;
        self.input_buf.clear();
        cx.notify();
    }

    fn render_recovery(
        &mut self,
        theme: Theme,
        name: &str,
        path: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(txt(
                "GLYPH did not shut down cleanly last time. An autosaved project is available.",
                theme.text_muted,
                text_size::MD,
            ))
            .child(bold(name.to_string(), theme.text, text_size::LG))
            .child(txt(
                path.unwrap_or("Unsaved project"),
                theme.text_faint,
                text_size::SM,
            ))
            .into_any_element();
        let footer = div()
            .flex()
            .flex_row()
            .gap(px(space::SM))
            .child(button(
                "recover-discard",
                theme,
                "Discard",
                BtnKind::Secondary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.ctl.accept_recovery(false);
                    this.studio_cache.clear();
                    this.compare_cache.clear();
                    this.theme = Theme::for_dark(this.ctl.theme_dark);
                    cx.notify();
                }),
            ))
            .child(button(
                "recover-adopt",
                theme,
                "Restore",
                BtnKind::Primary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.ctl.accept_recovery(true);
                    this.studio_cache.clear();
                    this.compare_cache.clear();
                    this.theme = Theme::for_dark(this.ctl.theme_dark);
                    cx.notify();
                }),
            ))
            .into_any_element();
        self.modal(theme, "Recover unsaved project", body, footer, cx)
    }

    fn render_confirm_discard(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let body = txt(
            "This project has unsaved changes. Discard them?",
            theme.text_muted,
            text_size::MD,
        )
        .into_any_element();
        let footer = div()
            .flex()
            .flex_row()
            .gap(px(space::SM))
            .child(button(
                "discard-cancel",
                theme,
                "Keep editing",
                BtnKind::Secondary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.ctl.dialog = None;
                    cx.notify();
                }),
            ))
            .child(button(
                "discard-confirm",
                theme,
                "Discard changes",
                BtnKind::Danger,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.ctl.dialog = None;
                    cx.notify();
                }),
            ))
            .into_any_element();
        self.modal(theme, "Unsaved changes", body, footer, cx)
    }

    // ---- settings ------------------------------------------------------------

    fn settings_row(
        theme: Theme,
        label: &'static str,
        hint: &'static str,
        control: impl IntoElement,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(space::MD))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(txt(label, theme.text, text_size::MD))
                    .child(txt(hint, theme.text_faint, text_size::XS)),
            )
            .child(control)
    }

    fn render_settings(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let dark = self.ctl.theme_dark;
        let left = self.ctl.left_panel;
        let right = self.ctl.right_panel;
        let hide = self.ctl.hide_panels;
        let allow_pro = self.ctl.allow_pro;
        let ws = self.ctl.workspace;

        let appearance = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(section_header(theme, "APPEARANCE"))
            .child(Self::settings_row(
                theme,
                "Dark theme",
                "Switch between the dark and light palettes",
                checkbox(
                    "set-dark",
                    theme,
                    dark,
                    "Dark",
                    cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                        let res = this.ctl.toggle_theme();
                        this.report(res, cx);
                        this.theme = Theme::for_dark(this.ctl.theme_dark);
                        cx.notify();
                    }),
                ),
            ));

        let workspace_section = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(section_header(theme, "WORKSPACE"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(space::SM))
                    .child(tab_button(
                        "set-ws-studio",
                        theme,
                        "Studio",
                        ws == Workspace::Studio,
                        cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                            let res = this.ctl.set_workspace(Workspace::Studio);
                            this.report(res, cx);
                            cx.notify();
                        }),
                    ))
                    .child(tab_button(
                        "set-ws-flow",
                        theme,
                        "Flow",
                        ws == Workspace::Flow,
                        cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                            let res = this.ctl.set_workspace(Workspace::Flow);
                            this.report(res, cx);
                            cx.notify();
                        }),
                    ))
                    .child(tab_button(
                        "set-ws-media",
                        theme,
                        "Media",
                        ws == Workspace::Media,
                        cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                            let res = this.ctl.set_workspace(Workspace::Media);
                            this.report(res, cx);
                            cx.notify();
                        }),
                    )),
            );

        let panels = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(section_header(theme, "PANELS"))
            .child(Self::settings_row(
                theme,
                "Left panel",
                "Style browser and presets",
                checkbox(
                    "set-left",
                    theme,
                    left,
                    "Show",
                    cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                        let res = this.ctl.toggle_left_panel();
                        this.report(res, cx);
                        cx.notify();
                    }),
                ),
            ))
            .child(Self::settings_row(
                theme,
                "Right panel",
                "Effect inspector and parameters",
                checkbox(
                    "set-right",
                    theme,
                    right,
                    "Show",
                    cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                        let res = this.ctl.toggle_right_panel();
                        this.report(res, cx);
                        cx.notify();
                    }),
                ),
            ))
            .child(Self::settings_row(
                theme,
                "Focus mode",
                "Hide both panels to maximise the canvas",
                checkbox(
                    "set-hide",
                    theme,
                    hide,
                    "Hide panels",
                    cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                        let res = this.ctl.toggle_hide_panels();
                        this.report(res, cx);
                        cx.notify();
                    }),
                ),
            ));

        let advanced = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(section_header(theme, "EFFECTS"))
            .child(Self::settings_row(
                theme,
                "Pro effects",
                "Allow Pro-only post effects and styles",
                checkbox(
                    "set-pro",
                    theme,
                    allow_pro,
                    "Enabled",
                    cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                        let next = !this.ctl.allow_pro;
                        let res = this.ctl.update_settings(|s| s.allow_pro = next);
                        this.report(res, cx);
                        cx.notify();
                    }),
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(txt(
                        format!("Autosave interval: {} ms", self.ctl.autosave_interval_ms),
                        theme.text_muted,
                        text_size::SM,
                    ))
                    .child(txt(
                        self.ctl.settings_path().display().to_string(),
                        theme.text_faint,
                        text_size::XS,
                    )),
            );

        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::LG))
            .child(appearance)
            .child(workspace_section)
            .child(panels)
            .child(advanced)
            .into_any_element();
        let footer = div()
            .flex()
            .flex_row()
            .gap(px(space::SM))
            .child(button(
                "settings-shortcuts",
                theme,
                "Shortcuts…",
                BtnKind::Secondary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.overlay = Overlay::Shortcuts;
                    this.input_focus = None;
                    cx.notify();
                }),
            ))
            .child(button(
                "settings-done",
                theme,
                "Done",
                BtnKind::Primary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.close_overlay(cx);
                }),
            ))
            .into_any_element();
        self.modal(theme, "Settings", body, footer, cx)
    }

    // ---- export --------------------------------------------------------------

    fn export_format_button(
        &self,
        id: String,
        theme: Theme,
        f: Format,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.export.format == f;
        let hover = theme.hover_bg;
        div()
            .id(SharedString::from(id))
            .flex()
            .items_center()
            .justify_center()
            .h(px(30.0))
            .px(px(space::MD))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(c(if selected { theme.accent } else { theme.border }))
            .bg(c(if selected {
                theme.accent
            } else {
                theme.input_bg
            }))
            .text_size(px(text_size::MD))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(c(if selected {
                theme.accent_text
            } else {
                theme.text
            }))
            .cursor_pointer()
            .hover(move |s| s.bg(c(if selected { theme.accent_hover } else { hover })))
            .child(format_label(f))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _w, cx| {
                this.export.format = f;
                this.export.path = retarget_export_path(&this.export.path, f);
                if f.is_video() && this.export.duration <= 0.0 {
                    this.export.duration = 1.0;
                }
                cx.notify();
            }))
    }

    fn render_export(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let export = self.export.clone();
        let draft_opts = ExportOptions {
            format: export.format,
            scale: export.scale,
            fps: export.fps,
            duration_s: export.duration,
            loop_on: true,
            quality: export.quality,
            transparent: false,
            audio_source: None,
            crop: self.ctl.doc.crop,
        };
        let problem = validate_options(&draft_opts).err().map(|e| e.message);
        let video = export.format.is_video();

        let mut format_grid = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(section_header(theme, "FORMAT"));
        let mut stills = div().flex().flex_row().flex_wrap().gap(px(space::SM));
        for f in STILL_FORMATS {
            stills = stills.child(self.export_format_button(
                format!("export-fmt-{}", f.id()),
                theme,
                f,
                cx,
            ));
        }
        let mut vids = div().flex().flex_row().gap(px(space::SM));
        for f in VIDEO_FORMATS {
            vids = vids.child(self.export_format_button(
                format!("export-fmt-{}", f.id()),
                theme,
                f,
                cx,
            ));
        }
        format_grid = format_grid.child(stills).child(vids);

        let destination = div()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(section_header(theme, "DESTINATION"))
            .child(field_display(
                "export-path",
                theme,
                &export.path,
                "Choose a destination…",
                false,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    let path = this.export.path.clone();
                    this.open_path_dialog(PathKind::ExportPath, &path, cx);
                }),
            ));

        let mut scales = div().flex().flex_row().gap(px(space::XS));
        for (s, label) in [(1.0f32, "1x"), (2.0, "2x"), (3.0, "3x"), (4.0, "4x")] {
            let selected = (export.scale - s).abs() < 0.01;
            scales = scales.child(tab_button(
                SharedString::from(format!("export-scale-{s}")),
                theme,
                label,
                selected,
                cx.listener(move |this, _: &gpui::ClickEvent, _w, cx| {
                    this.export.scale = s;
                    cx.notify();
                }),
            ));
        }
        let scale_row =
            Self::settings_row(theme, "Scale", "Upscale the render before encoding", scales);

        let mut extra = div().flex().flex_col().gap(px(space::SM));
        if video {
            let mut fps_btns = div().flex().flex_row().gap(px(space::XS));
            for (fps, label) in [(12.0f32, "12"), (24.0, "24"), (30.0, "30"), (60.0, "60")] {
                let selected = (export.fps - fps).abs() < 0.01;
                fps_btns = fps_btns.child(tab_button(
                    SharedString::from(format!("export-fps-{fps}")),
                    theme,
                    label,
                    selected,
                    cx.listener(move |this, _: &gpui::ClickEvent, _w, cx| {
                        this.export.fps = fps;
                        cx.notify();
                    }),
                ));
            }
            extra = extra.child(Self::settings_row(
                theme,
                "Frame rate",
                "Frames per second for animated formats",
                fps_btns,
            ));
            let mut durations = div().flex().flex_row().gap(px(space::XS));
            for (secs, label) in [
                (1.0f32, "1s"),
                (2.0, "2s"),
                (3.0, "3s"),
                (5.0, "5s"),
                (10.0, "10s"),
            ] {
                let selected = (export.duration - secs).abs() < 0.01;
                durations = durations.child(tab_button(
                    SharedString::from(format!("export-dur-{secs}")),
                    theme,
                    label,
                    selected,
                    cx.listener(move |this, _: &gpui::ClickEvent, _w, cx| {
                        this.export.duration = secs;
                        cx.notify();
                    }),
                ));
            }
            extra = extra.child(Self::settings_row(
                theme,
                "Duration",
                "Length of the exported clip",
                durations,
            ));
        }
        let mut quality_btns = div().flex().flex_row().gap(px(space::XS));
        for (q, qlabel) in [(60u8, "Low"), (80, "Medium"), (90, "High"), (100, "Max")] {
            let selected = export.quality == q;
            quality_btns = quality_btns.child(tab_button(
                SharedString::from(format!("export-q-{q}")),
                theme,
                qlabel,
                selected,
                cx.listener(move |this, _: &gpui::ClickEvent, _w, cx| {
                    this.export.quality = q;
                    cx.notify();
                }),
            ));
        }
        extra = extra.child(Self::settings_row(
            theme,
            "Quality",
            "Encoder quality for lossy formats",
            quality_btns,
        ));
        if video
            && self
                .ctl
                .video_info
                .as_ref()
                .map(|i| i.audio.is_some())
                .unwrap_or(false)
        {
            let audio = export.audio;
            extra = extra.child(Self::settings_row(
                theme,
                "Audio",
                "Mux the source video's audio track",
                checkbox(
                    "export-audio",
                    theme,
                    audio,
                    "Include audio",
                    cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                        this.export.audio = !this.export.audio;
                        cx.notify();
                    }),
                ),
            ));
        }

        let status: AnyElement = match &self.ctl.export {
            ExportState::Running { progress, .. } => {
                let p = progress
                    .lock()
                    .map(|p| (p.done, p.total, p.phase))
                    .unwrap_or((0, 1, "Working"));
                let fraction = if p.1 == 0 {
                    0.0
                } else {
                    (p.0 as f32 / p.1 as f32).clamp(0.0, 1.0)
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child(txt(
                        format!("{} — {} / {}", p.2, p.0, p.1),
                        theme.text_muted,
                        text_size::SM,
                    ))
                    .child(slider_visual(theme, fraction, true))
                    .into_any_element()
            }
            ExportState::Done {
                path,
                bytes,
                elapsed_ms,
            } => div()
                .rounded(px(radius::MD))
                .bg(c(theme.accent_soft))
                .px(px(space::SM))
                .py(px(space::XS))
                .child(txt(
                    format!(
                        "Exported {} ({} KB in {} ms)",
                        path.display(),
                        bytes / 1024,
                        elapsed_ms
                    ),
                    theme.text,
                    text_size::SM,
                ))
                .into_any_element(),
            ExportState::Failed { message, .. } => div()
                .rounded(px(radius::MD))
                .bg(c(theme.accent_soft))
                .px(px(space::SM))
                .py(px(space::XS))
                .child(txt(
                    format!("Export failed: {message}"),
                    theme.danger,
                    text_size::SM,
                ))
                .into_any_element(),
            ExportState::Cancelled => txt(
                "Last export was cancelled.",
                theme.text_faint,
                text_size::SM,
            )
            .into_any_element(),
            ExportState::Idle => div().into_any_element(),
        };

        let warning: AnyElement = match &problem {
            Some(msg) => {
                txt(format!("Cannot export: {msg}"), theme.danger, text_size::SM).into_any_element()
            }
            None => div().into_any_element(),
        };

        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::LG))
            .child(format_grid)
            .child(destination)
            .child(scale_row)
            .child(extra)
            .child(warning)
            .child(status)
            .into_any_element();
        let can_export =
            problem.is_none() && !matches!(self.ctl.export, ExportState::Running { .. });
        let footer = div()
            .flex()
            .flex_row()
            .gap(px(space::SM))
            .when(
                matches!(self.ctl.export, ExportState::Running { .. }),
                |row| {
                    row.child(button(
                        "export-cancel-job",
                        theme,
                        "Cancel export",
                        BtnKind::Secondary,
                        cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                            this.ctl.cancel_export();
                            cx.notify();
                        }),
                    ))
                },
            )
            .child(button(
                "export-close",
                theme,
                "Close",
                BtnKind::Secondary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.close_overlay(cx);
                }),
            ))
            .child(div().when(!can_export, |d| d.opacity(0.5)).child(button(
                "export-run",
                theme,
                "Export",
                BtnKind::Primary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    let path = this.export.path.trim().to_string();
                    if path.is_empty() {
                        this.ctl
                            .toast(ToastLevel::Warning, "Choose an export destination");
                        cx.notify();
                        return;
                    }
                    this.close_overlay(cx);
                    this.export_now(std::path::PathBuf::from(path), cx);
                }),
            )))
            .into_any_element();
        self.modal(theme, "Export", body, footer, cx)
    }

    // ---- path prompt ---------------------------------------------------------

    fn render_path(&mut self, theme: Theme, kind: &PathKind, cx: &mut Context<Self>) -> AnyElement {
        let (title, hint) = path_title(kind);
        let focused = matches!(self.input_focus, Some(InputTarget::Path(_)));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(txt(hint, theme.text_muted, text_size::SM))
            .child(field_display(
                "path-input",
                theme,
                &self.input_buf,
                "Type a path…",
                focused,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    if this.input_focus.is_none() {
                        if let Overlay::Path(k) = this.overlay.clone() {
                            this.input_focus = Some(InputTarget::Path(k));
                        }
                    }
                    cx.notify();
                }),
            ))
            .child(txt(
                "Enter to confirm · Esc to cancel",
                theme.text_faint,
                text_size::XS,
            ))
            .into_any_element();
        let target = InputTarget::Path(kind.clone());
        let primary = match kind {
            PathKind::OpenImage | PathKind::OpenVideo | PathKind::OpenProject => "Open",
            PathKind::ExportPath => "Use path",
            _ => "Save",
        };
        let footer = div()
            .flex()
            .flex_row()
            .gap(px(space::SM))
            .child(button(
                "path-cancel",
                theme,
                "Cancel",
                BtnKind::Secondary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.close_overlay(cx);
                }),
            ))
            .child(button(
                "path-confirm",
                theme,
                primary,
                BtnKind::Primary,
                cx.listener(move |this, _: &gpui::ClickEvent, w, cx| {
                    this.submit_input(target.clone(), w, cx);
                }),
            ))
            .into_any_element();
        self.modal(theme, title, body, footer, cx)
    }

    // ---- shortcuts -----------------------------------------------------------

    fn render_shortcuts(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let editing: Option<String> = match &self.input_focus {
            Some(InputTarget::Shortcut { cmd_id }) => Some(cmd_id.clone()),
            _ => None,
        };
        let mut list = div().flex().flex_col().gap(px(space::XS));
        for cmd in Command::ALL {
            let binding = self
                .ctl
                .shortcuts
                .binding(cmd)
                .unwrap_or_else(|| "—".to_string());
            let is_editing = editing.as_deref() == Some(cmd.id());
            let control: AnyElement = if is_editing {
                field_display(
                    SharedString::from(format!("sc-input-{}", cmd.id())),
                    theme,
                    &self.input_buf,
                    "Press a shortcut…",
                    true,
                    cx.listener(|_, _: &gpui::ClickEvent, _w, _cx| {}),
                )
                .w(px(150.0))
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::SM))
                    .child(keycap(theme, binding))
                    .child(button(
                        SharedString::from(format!("sc-edit-{}", cmd.id())),
                        theme,
                        "Edit",
                        BtnKind::Ghost,
                        cx.listener(move |this, _: &gpui::ClickEvent, _w, cx| {
                            this.input_focus = Some(InputTarget::Shortcut {
                                cmd_id: cmd.id().to_string(),
                            });
                            this.input_buf.clear();
                            cx.notify();
                        }),
                    ))
                    .into_any_element()
            };
            list = list.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(space::MD))
                    .h(px(28.0))
                    .child(txt(
                        cmd.label(),
                        if is_editing { theme.accent } else { theme.text },
                        text_size::MD,
                    ))
                    .child(control),
            );
        }
        let hint = if editing.is_some() {
            "Press a key combination, then Enter to save (Backspace to clear)"
        } else {
            "Select Edit on a command to rebind it"
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(txt(hint, theme.text_faint, text_size::XS))
            .child(list)
            .into_any_element();
        let footer = div()
            .flex()
            .flex_row()
            .gap(px(space::SM))
            .child(button(
                "sc-reset",
                theme,
                "Reset defaults",
                BtnKind::Secondary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    let res = this.ctl.reset_shortcuts();
                    this.report(res, cx);
                    this.input_focus = None;
                    this.input_buf.clear();
                    cx.notify();
                }),
            ))
            .child(button(
                "sc-done",
                theme,
                "Done",
                BtnKind::Primary,
                cx.listener(|this, _: &gpui::ClickEvent, _w, cx| {
                    this.close_overlay(cx);
                }),
            ))
            .into_any_element();
        self.modal(theme, "Keyboard shortcuts", body, footer, cx)
    }

    // ---- command palette -----------------------------------------------------

    fn render_palette(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let matches = self.ctl.shortcuts.palette_matches(&self.input_buf);
        let mut rows = div()
            .id("palette-rows")
            .flex()
            .flex_col()
            .gap(px(space::XXS));
        if matches.is_empty() {
            rows = rows.child(
                txt("No matching commands", theme.text_faint, text_size::MD).py(px(space::MD)),
            );
        }
        for (i, cmd) in matches.iter().enumerate().take(10) {
            let selected = i == self.palette_index;
            let binding = self.ctl.shortcuts.binding(*cmd).unwrap_or_default();
            let cmd = *cmd;
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("palette-row-{i}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .h(px(30.0))
                    .px(px(space::SM))
                    .rounded(px(radius::MD))
                    .when(selected, |d| d.bg(c(theme.accent_soft)))
                    .cursor_pointer()
                    .hover(move |s| s.bg(c(theme.hover_bg)))
                    .child(txt(
                        cmd.label(),
                        if selected { theme.accent } else { theme.text },
                        text_size::MD,
                    ))
                    .child(keycap(theme, binding))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, w, cx| {
                        this.overlay = Overlay::None;
                        this.input_focus = None;
                        this.input_buf.clear();
                        this.run_command(cmd, w, cx);
                    })),
            );
        }
        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(field_display(
                "palette-query",
                theme,
                &self.input_buf,
                "Type a command…",
                true,
                cx.listener(|_, _: &gpui::ClickEvent, _w, _cx| {}),
            ))
            .child(rows)
            .into_any_element();
        let footer = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(space::SM))
            .child(keycap(theme, "Up/Down"))
            .child(txt("Navigate", theme.text_faint, text_size::XS))
            .child(keycap(theme, "Enter"))
            .child(txt("Run", theme.text_faint, text_size::XS))
            .into_any_element();
        self.modal(theme, "Command palette", body, footer, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_path_kind_has_a_title_and_hint() {
        let kinds = [
            PathKind::OpenImage,
            PathKind::OpenVideo,
            PathKind::OpenProject,
            PathKind::SaveProject,
            PathKind::RecipeName,
            PathKind::GenDirection,
            PathKind::TextContent,
            PathKind::ExportPath,
            PathKind::FlowParam {
                node: "n1".into(),
                key: "amount".into(),
            },
        ];
        for k in kinds {
            let (title, hint) = path_title(&k);
            assert!(!title.is_empty());
            assert!(!hint.is_empty());
        }
    }

    #[test]
    fn format_labels_and_groups_cover_all_formats() {
        let all: Vec<Format> = STILL_FORMATS
            .iter()
            .chain(VIDEO_FORMATS.iter())
            .copied()
            .collect();
        assert_eq!(all.len(), 8);
        for f in &all {
            assert!(!format_label(*f).is_empty());
            assert!(!f.id().is_empty());
            assert!(!f.extension().is_empty());
        }
        assert!(STILL_FORMATS.iter().all(|f| !f.is_video()));
        assert!(VIDEO_FORMATS.iter().all(|f| f.is_video()));
    }
}
