//! GLYPH desktop application entry point. Initialises the GPUI platform,
//! opens the main window and connects it to the headless bridge controller.

mod app;
mod flow;
mod media;
mod overlays;
mod render_image;
mod studio;
mod theme;
mod widgets;

use app::{GlyphApp, SmokeOptions};
use glyph_gpui_bridge::{now_ms, App as Ctl, Workspace};
use gpui::{
    px, size, App, AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions,
};
use std::path::PathBuf;

fn parse_args() -> (Option<PathBuf>, Option<SmokeOptions>, Option<PathBuf>) {
    let mut data_dir = None;
    let mut smoke = None;
    let mut open = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--data-dir" if i + 1 < args.len() => {
                data_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--smoke-ms" if i + 1 < args.len() => {
                let ms = args[i + 1].parse::<u64>().unwrap_or(1500);
                let s = smoke.get_or_insert_with(SmokeOptions::default);
                s.quit_after_ms = ms;
                i += 2;
            }
            "--open" if i + 1 < args.len() => {
                open = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--image" if i + 1 < args.len() => {
                let s = smoke.get_or_insert_with(SmokeOptions::default);
                s.open_image = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--video" if i + 1 < args.len() => {
                let s = smoke.get_or_insert_with(SmokeOptions::default);
                s.open_video = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--export" if i + 1 < args.len() => {
                let s = smoke.get_or_insert_with(SmokeOptions::default);
                s.export_to = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--flow" => {
                let s = smoke.get_or_insert_with(SmokeOptions::default);
                s.runs_flow = true;
                i += 1;
            }
            "--gpu" => {
                let s = smoke.get_or_insert_with(SmokeOptions::default);
                s.gpu_post = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    (data_dir, smoke, open)
}

fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("GLYPH_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Glyph")
}

fn main() {
    let (data_dir, smoke, open) = parse_args();
    let data_dir = data_dir.unwrap_or_else(default_data_dir);
    let mut ctl = Ctl::new(data_dir, now_ms());
    if smoke.as_ref().is_some_and(|s| s.gpu_post)
        || std::env::var("GLYPH_GPU").is_ok_and(|v| v == "1")
    {
        ctl.enable_gpu_post();
        eprintln!("[glyph] {}", ctl.gpu_status);
    }
    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("GLYPH".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let smoke_in = smoke.clone();
            let open_in = open.clone();
            cx.open_window(options, move |window, cx| {
                let smoke = smoke_in.clone();
                let open = open_in.clone();
                let view = cx.new(|cx| GlyphApp::new(ctl, window, cx));
                view.update(cx, |app, cx| {
                    app.smoke = smoke.clone();
                    if let Some(s) = &smoke {
                        if let Some(path) = &s.open_image {
                            if let Err(e) = app.ctl.import_image_file(path) {
                                app.ctl.error(&e);
                            }
                        }
                        if let Some(path) = &s.open_video {
                            if let Err(e) = app.ctl.open_video_session(path, now_ms()) {
                                app.ctl.error(&e);
                            }
                        }
                        if s.runs_flow {
                            let _ = app.ctl.set_workspace(Workspace::Flow);
                            let img = app.ctl.add_flow_node("input.image", 0.0, 0.0);
                            let style = app.ctl.add_flow_node("style.renderer", 120.0, 0.0);
                            let render = app.ctl.add_flow_node("render.style", 240.0, 0.0);
                            let out = app.ctl.add_flow_node("output.image", 360.0, 0.0);
                            if let (Ok(img), Ok(style), Ok(render), Ok(out)) =
                                (img, style, render, out)
                            {
                                let _ = app.ctl.connect_flow(&img, "image", &render, "image");
                                let _ = app.ctl.connect_flow(&style, "style", &render, "style");
                                let _ = app.ctl.connect_flow(&render, "image", &out, "image");
                            }
                            if let Err(e) = app.ctl.run_flow() {
                                app.ctl.error(&e);
                            }
                        }
                    }
                    if let Some(path) = &open {
                        if let Err(e) = app.ctl.open_path(path) {
                            app.ctl.error(&e);
                        }
                    }
                    cx.notify();
                });
                view
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
