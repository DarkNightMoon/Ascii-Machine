//! Media workspace: open videos, preview decoded frames, transport controls,
//! a scrubbable timeline synced to the decoder and video export entry points.

use crate::app::{Drag, GlyphApp, PathKind};
use crate::theme::{c, radius, space, text_size, Theme};
use crate::widgets::*;
use gpui::prelude::*;
use gpui::{
    div, img, px, AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, ObjectFit,
    SharedString, Window,
};

const TIMELINE_H: f32 = 68.0;

fn fit_dims(bw: f32, bh: f32, max_w: f32, max_h: f32) -> (f32, f32) {
    if bw <= 0.0 || bh <= 0.0 || max_w <= 0.0 || max_h <= 0.0 {
        return (1.0, 1.0);
    }
    let s = (max_w / bw).min(max_h / bh);
    ((bw * s).max(1.0), (bh * s).max(1.0))
}

fn timecode(t: f64) -> String {
    let t = t.max(0.0);
    let m = (t / 60.0).floor() as u32;
    let s = (t % 60.0).floor() as u32;
    let cs = ((t - t.floor()) * 100.0).floor() as u32;
    format!("{m:02}:{s:02}.{cs:02}")
}

impl GlyphApp {
    pub fn render_media(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let vw = window.viewport_size().width.to_f64() as f32;
        let vh = window.viewport_size().height.to_f64() as f32;
        self.last_viewport_w = vw;
        self.last_viewport_h = vh;
        let show_left = self.ctl.left_panel && !self.ctl.hide_panels;
        let left_w = if show_left { FLOW_CATALOG_W } else { 0.0 };
        let w = (vw - left_w).max(200.0);
        let h = (vh - TITLEBAR_H - STATUSBAR_H).max(160.0);

        let mut row = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_hidden();
        if show_left {
            row = row.child(self.media_sidebar(theme, cx));
        }
        row = row.child(self.media_center(theme, w, h, cx));
        row.into_any_element()
    }

    fn media_sidebar(&mut self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let mut body: Vec<AnyElement> = Vec::new();
        body.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(space::MD))
                .pt(px(space::MD))
                .pb(px(space::XS))
                .child(bold("Media", theme.text, text_size::LG))
                .into_any_element(),
        );
        body.push(
            div()
                .flex()
                .flex_col()
                .gap(px(space::SM))
                .px(px(space::MD))
                .child(button(
                    "media-open-video",
                    theme,
                    "Open video…",
                    BtnKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.pick_file(PathKind::OpenVideo, cx);
                    }),
                ))
                .child(button(
                    "media-open-image",
                    theme,
                    "Import still image…",
                    BtnKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.pick_file(PathKind::OpenImage, cx);
                    }),
                ))
                .into_any_element(),
        );
        body.push(divider(theme).into_any_element());

        if let Some(info) = self.ctl.video_info.clone() {
            body.push(section_header(theme, "SOURCE").into_any_element());
            let name = std::path::Path::new(&info.path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("video")
                .to_string();
            body.push(txt(name, theme.text, text_size::MD).into_any_element());
            let rows = vec![
                ("Resolution", format!("{}×{}", info.width, info.height)),
                ("Frame rate", format!("{:.2} fps", info.fps)),
                ("Duration", timecode(info.duration)),
                ("Frames", info.frames.to_string()),
                ("Video codec", info.video_codec.clone()),
                ("Pixel format", info.pixel_format.clone()),
                (
                    "Audio",
                    if info.audio.is_some() {
                        "present".to_string()
                    } else {
                        "none".to_string()
                    },
                ),
                (
                    "File size",
                    format!("{:.1} MB", info.size_bytes as f64 / (1024.0 * 1024.0)),
                ),
            ];
            for (k, v) in rows {
                body.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(txt(k.to_string(), theme.text_muted, text_size::SM))
                        .child(txt(v, theme.text, text_size::SM))
                        .into_any_element(),
                );
            }
            body.push(divider(theme).into_any_element());
        } else {
            body.push(
                empty_state(
                    theme,
                    "No video loaded",
                    "Open an MP4, WebM or GIF to scrub frames, play back and export video.",
                )
                .into_any_element(),
            );
        }

        if let Some(err) = self.ctl.video_error.clone() {
            body.push(txt(err, theme.danger, text_size::SM).into_any_element());
        }

        if self.ctl.video_playback.is_some() {
            body.push(section_header(theme, "TRANSPORT").into_any_element());
            let playing = self.ctl.video_is_playing();
            let speed = self
                .ctl
                .video_playback
                .as_ref()
                .map(|p| p.speed)
                .unwrap_or(1.0);
            body.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::SM))
                    .w_full()
                    .child(button(
                        "media-step-back",
                        theme,
                        "◀ Frame",
                        BtnKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.ctl.video_step(-1);
                            this.sync_media_scrub();
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        if playing { "media-pause" } else { "media-play" },
                        theme,
                        if playing { "Pause" } else { "Play" },
                        BtnKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.ctl.video_toggle_play();
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        "media-step-fwd",
                        theme,
                        "Frame ▶",
                        BtnKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.ctl.video_step(1);
                            this.sync_media_scrub();
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
            );
            let mut speeds = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(space::XS))
                .w_full()
                .child(caps(theme, "SPEED"));
            for s in [0.5f32, 1.0, 1.5, 2.0] {
                let active = (speed - s).abs() < 0.01;
                speeds = speeds.child(
                    div()
                        .id(SharedString::from(format!("media-speed-{s}")))
                        .px(px(space::SM))
                        .h(px(24.0))
                        .flex()
                        .items_center()
                        .rounded(px(radius::SM))
                        .border_1()
                        .border_color(c(if active { theme.accent } else { theme.border }))
                        .when(active, |el| el.bg(c(theme.accent_soft)))
                        .cursor_pointer()
                        .child(txt(
                            format!("{s}×"),
                            if active {
                                theme.accent
                            } else {
                                theme.text_muted
                            },
                            text_size::XS,
                        ))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            if let Err(e) = this.ctl.video_set_speed(s) {
                                this.ctl.error(&e);
                            }
                            cx.notify();
                        })),
                );
            }
            body.push(speeds.into_any_element());
            body.push(divider(theme).into_any_element());
            body.push(section_header(theme, "EXPORT").into_any_element());
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .w_full()
                    .child(button(
                        "media-export-video",
                        theme,
                        "Export video…",
                        BtnKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.open_video_export_sheet();
                            cx.notify();
                        }),
                    ))
                    .child(
                        txt(
                            "Uses the current style to re-render every frame through FFmpeg. Choose format, scale, frame rate and audio in the export sheet.",
                            theme.text_faint,
                            text_size::XS,
                        ),
                    )
                    .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(FLOW_CATALOG_W))
            .h_full()
            .bg(c(theme.panel_bg))
            .border_r(px(1.0))
            .border_color(c(theme.border))
            .child(
                div()
                    .id("media-sidebar-scroll")
                    .flex()
                    .flex_col()
                    .gap(px(space::SM))
                    .flex_1()
                    .min_h(px(0.0))
                    .pb(px(space::MD))
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }

    fn media_center(&mut self, theme: Theme, w: f32, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let preview_h = (h - TIMELINE_H).max(120.0);
        let image = self.media_cache.source(self.ctl.video_frame.as_deref());
        let has_video = self.ctl.video_playback.is_some();

        let preview: AnyElement = if let Some(src) = image {
            let frame = self.ctl.video_frame.as_ref().unwrap();
            let (dw, dh) = fit_dims(
                frame.width as f32,
                frame.height as f32,
                (w - 32.0).max(1.0),
                (preview_h - 32.0).max(1.0),
            );
            div()
                .relative()
                .w_full()
                .h(px(preview_h))
                .bg(c(theme.canvas_bg))
                .overflow_hidden()
                .child(
                    img(src)
                        .absolute()
                        .left(px(((w - dw) * 0.5).max(0.0)))
                        .top(px(((preview_h - dh) * 0.5).max(0.0)))
                        .w(px(dw))
                        .h(px(dh))
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .h(px(preview_h))
                .bg(c(theme.canvas_bg))
                .child(
                    empty_state(
                        theme,
                        "Media preview",
                        "Open a video from the left panel to inspect frames, scrub the timeline and export.",
                    ),
                )
                .into_any_element()
        };

        let timeline = self.media_timeline(theme, w, cx);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .child(preview)
            .when(has_video, |el| el.child(timeline))
            .into_any_element()
    }

    fn media_timeline(&mut self, theme: Theme, w: f32, cx: &mut Context<Self>) -> AnyElement {
        let info = self.ctl.video_info.clone();
        let duration = info.as_ref().map(|i| i.duration).unwrap_or(0.0).max(1e-3);
        let t = self.ctl.video_current_time();
        let ratio = (t / duration).clamp(0.0, 1.0) as f32;
        let track_w = (w - 48.0).max(1.0);
        let track_pad = 20.0;
        let play_x = track_pad + ratio * track_w;
        let playing = self.ctl.video_is_playing();
        let playing_color = if playing {
            theme.accent
        } else {
            theme.accent_hover
        };

        let track = div()
            .id("media-timeline-track")
            .relative()
            .mx(px(track_pad))
            .mt(px(22.0))
            .w(px(track_w))
            .h(px(28.0))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    let x = ev.position.x.to_f64() as f32;
                    let vw = window.viewport_size().width.to_f64() as f32;
                    let t =
                        ((x - this.media_track_x(vw)) / track_w).clamp(0.0, 1.0) as f64 * duration;
                    this.media_scrub = t;
                    this.drag = Some(Drag::MediaScrub { width: track_w });
                    this.ctl.video_seek_playhead_only(t);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(10.0))
                    .w(px(track_w))
                    .h(px(8.0))
                    .rounded(px(4.0))
                    .bg(c(theme.input_bg))
                    .border_1()
                    .border_color(c(theme.border)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(10.0))
                    .w(px((track_w * ratio).max(0.0)))
                    .h(px(8.0))
                    .rounded(px(4.0))
                    .bg(c(playing_color)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(play_x - 1.5))
                    .top(px(4.0))
                    .w(px(3.0))
                    .h(px(20.0))
                    .rounded(px(1.5))
                    .bg(c(theme.text)),
            )
            .child(
                div()
                    .absolute()
                    .left(px((play_x - 5.0).max(0.0)))
                    .top(px(1.0))
                    .size(px(10.0))
                    .rounded(px(5.0))
                    .bg(c(theme.text)),
            );

        let labels = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .mx(px(track_pad))
            .mt(px(4.0))
            .child(txt(
                format!("{} / {}", timecode(t), timecode(duration)),
                theme.text,
                text_size::XS,
            ))
            .child(txt(
                format!(
                    "frame {:03}",
                    info.as_ref().map(|i| i.frame_at(t)).unwrap_or(0)
                ),
                theme.text_faint,
                text_size::XS,
            ));

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .h(px(TIMELINE_H))
            .bg(c(theme.panel_bg))
            .border_t(px(1.0))
            .border_color(c(theme.border))
            .child(track)
            .child(labels)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_dims_preserves_aspect_within_bounds() {
        let (w, h) = fit_dims(1920.0, 1080.0, 800.0, 600.0);
        assert!((w - 800.0).abs() < 0.01);
        assert!((h - 450.0).abs() < 0.01);
        assert!((w / h - 16.0 / 9.0).abs() < 0.001);

        let (w, h) = fit_dims(640.0, 480.0, 1280.0, 480.0);
        assert!((w - 640.0).abs() < 0.01);
        assert!((h - 480.0).abs() < 0.01);
    }

    #[test]
    fn fit_dims_handles_degenerate_inputs() {
        assert_eq!(fit_dims(0.0, 100.0, 100.0, 100.0), (1.0, 1.0));
        assert_eq!(fit_dims(100.0, 100.0, 0.0, 100.0), (1.0, 1.0));
        let (w, h) = fit_dims(10000.0, 100.0, 1.0, 1.0);
        assert!(w >= 1.0 && h >= 1.0);
    }

    #[test]
    fn timecode_formats_minutes_seconds_centiseconds() {
        assert_eq!(timecode(0.0), "00:00.00");
        assert_eq!(timecode(65.25), "01:05.25");
        assert_eq!(timecode(-3.0), "00:00.00");
    }
}
