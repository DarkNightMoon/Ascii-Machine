mod common;
use glyph_export::{ExportOptions, Format};
use glyph_gpui_bridge::*;

fn app(tag: &str) -> App {
    let dir = common::temp_dir(tag);
    App::new(dir.join("data"), 1000)
}

#[test]
fn import_mode_param_undo_redo() {
    let mut a = app("bridge-undo");
    a.import_image_bytes("pic.png", &common::sample_png(40, 30))
        .unwrap();
    assert!(a.preview.is_some());
    let before = a.preview.clone().unwrap().data.clone();
    a.set_param("contrast", glyph_core::Value::Num(90.0))
        .unwrap();
    assert_ne!(a.preview.clone().unwrap().data, before);
    assert!(a.dirty);
    assert!(a.undo());
    assert_eq!(a.preview.clone().unwrap().data, before);
    assert!(a.redo());
    assert_ne!(a.preview.clone().unwrap().data, before);
    a.set_mode("characters").unwrap();
    assert_eq!(a.state.mode.id(), "characters");
    assert!(a.set_mode("nope").is_err());
    a.reset_params();
    assert_eq!(a.state.mode.id(), "characters");
    assert_eq!(a.doc.mode, "characters");
}

#[test]
fn save_open_roundtrip_and_recents() {
    let mut a = app("bridge-save");
    a.import_image_bytes("pic.png", &common::sample_png(24, 24))
        .unwrap();
    a.set_param("contrast", glyph_core::Value::Num(33.0))
        .unwrap();
    let p = common::temp_dir("bridge-save-files").join("proj.glyphproj");
    a.save_to(&p).unwrap();
    assert!(!a.dirty);
    assert_eq!(a.store.existing_recents().len(), 1);
    a.new_project();
    assert!(a.source.is_none());
    a.open_path(&p).unwrap();
    assert_eq!(a.path.as_deref(), Some(p.as_path()));
    assert!(a.source.is_some());
    assert_eq!(a.state.mode.id(), "dither");
    assert!(a.preview.is_some());
}

#[test]
fn autosave_tick_and_recovery() {
    let mut a = app("bridge-auto");
    a.import_image_bytes("pic.png", &common::sample_png(16, 16))
        .unwrap();
    assert!(!a.tick(1000));
    assert!(a.tick(1000 + a.autosave_interval_ms));
    assert!(
        !a.tick(1000 + 2 * a.autosave_interval_ms),
        "clean document does not autosave twice"
    );
    let rec = a.store.list_recovery();
    assert_eq!(rec.len(), 1);
    let mut b = app("bridge-auto-recover");
    b.store.begin_session().unwrap();
    let dir = a.store.data_dir.clone();
    b.store = glyph_project::ProjectStore::new(dir.clone());
    b.store.begin_session().unwrap();
    b.doc = glyph_project::Document::new("Recovered", "now");
    b.store.autosave(None, &mut b.doc).unwrap();
    assert!(b.startup_recovery(5000));
    match &b.dialog {
        Some(Dialog::Recover { name, .. }) => assert_eq!(name, "Recovered"),
        _ => panic!("expected recovery dialog"),
    }
    b.accept_recovery(true);
    assert_eq!(b.doc.meta.name, "Recovered");
    assert!(b.dirty);
}

#[test]
fn shortcuts_resolve_rebind_conflicts_and_palette() {
    let mut map = ShortcutMap::defaults();
    assert_eq!(
        map.resolve(&Shortcut::parse("Ctrl+S").unwrap()),
        Some(Command::SaveProject)
    );
    assert_eq!(
        map.resolve(&Shortcut::parse("ctrl+shift+s").unwrap()),
        Some(Command::SaveProjectAs)
    );
    assert_eq!(
        map.resolve(&Shortcut::from_event(true, false, false, "S")),
        Some(Command::SaveProject)
    );
    assert_eq!(
        map.resolve(&Shortcut::parse("Space").unwrap()),
        Some(Command::PlayPause)
    );
    assert_eq!(
        map.resolve(&Shortcut::from_event(false, false, false, "F1")),
        Some(Command::HelpShortcuts)
    );
    assert!(
        map.rebind(Command::ZoomIn, "Ctrl+S").is_err(),
        "conflict with Save"
    );
    map.rebind(Command::ZoomIn, "Ctrl+Shift+=").unwrap();
    assert_eq!(
        map.resolve(&Shortcut::parse("Ctrl+Shift+=").unwrap()),
        Some(Command::ZoomIn)
    );
    assert!(map.rebind(Command::ZoomIn, "not a shortcut").is_err());
    assert!(map.palette_matches("export").contains(&Command::Export));
    assert_eq!(map.palette_matches("").len(), Command::ALL.len());
}

#[test]
fn dispatch_commands_and_shortcut_handling() {
    let mut a = app("bridge-dispatch");
    a.import_image_bytes("pic.png", &common::sample_png(20, 20))
        .unwrap();
    a.handle_shortcut(&Shortcut::parse("Ctrl+K").unwrap())
        .unwrap();
    assert!(a.palette_open);
    a.dispatch(Command::CommandPalette);
    assert!(!a.palette_open);
    a.dispatch(Command::ZoomIn);
    assert!(a.zoom > 1.0);
    a.dispatch(Command::Zoom100);
    assert_eq!(a.zoom, 1.0);
    a.dispatch(Command::FlowWorkspace);
    assert_eq!(a.workspace, Workspace::Flow);
    a.dispatch(Command::FlowWorkspace);
    a.flow.add_node("input.image", 0.0, 0.0).unwrap();
    a.flow.add_node("generative.generate", 0.0, 0.0).unwrap();
    a.dispatch(Command::OrganiseGraph);
    a.dispatch(Command::CompareOriginal);
    assert!(a.compare_on);
    a.handle_shortcut(&Shortcut::parse("Ctrl+E").unwrap());
    assert_eq!(a.dialog, Some(Dialog::ExportSheet));
}

#[test]
fn quick_export_job_completes() {
    let mut a = app("bridge-export");
    a.import_image_bytes("pic.png", &common::sample_png(32, 32))
        .unwrap();
    let dir = common::temp_dir("bridge-export-out");
    let out = dir.join("out.png");
    a.start_export(
        ExportOptions {
            format: Format::Png,
            ..Default::default()
        },
        out.clone(),
    )
    .unwrap();
    // A second export while one is running is refused.
    assert!(a
        .start_export(ExportOptions::default(), dir.join("x.png"))
        .is_err());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !a.poll_export() {
        assert!(
            std::time::Instant::now() < deadline,
            "export did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    match &a.export {
        ExportState::Done { path, bytes, .. } => {
            assert_eq!(path, &out);
            assert!(*bytes > 100);
            let dec = glyph_media::decode_image_file(&out).unwrap();
            assert_eq!((dec.bitmap.width, dec.bitmap.height), (32, 32));
        }
        other => panic!("unexpected export state {other:?}"),
    }
    assert!(a.toasts.iter().any(|t| t.level == ToastLevel::Success));
}

#[test]
fn crop_rotate_flip_reach_preview_and_export() {
    use glyph_project::Crop;
    let mut a = app("bridge-crop-export");
    a.import_image_bytes("pic.png", &common::sample_png(40, 30))
        .unwrap();
    let full = a.preview.clone().unwrap();
    assert_eq!((full.width, full.height), (40, 30));
    a.set_crop(Crop {
        w: 0.5,
        h: 0.5,
        ..Default::default()
    })
    .unwrap();
    let cropped = a.preview.clone().unwrap();
    assert_eq!((cropped.width, cropped.height), (20, 15));
    assert!(a
        .set_crop(Crop {
            x: 0.8,
            w: 0.5,
            ..Default::default()
        })
        .is_err());
    assert_eq!(a.doc.crop.w, 0.5);
    a.set_crop(Crop {
        w: 0.5,
        h: 0.5,
        rotation: 90,
        ..Default::default()
    })
    .unwrap();
    let rotated = a.preview.clone().unwrap();
    assert_eq!((rotated.width, rotated.height), (15, 20));
    let out = common::temp_dir("bridge-crop-out").join("crop.png");
    a.start_export(
        ExportOptions {
            format: Format::Png,
            scale: 2.0,
            ..Default::default()
        },
        out.clone(),
    )
    .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !a.poll_export() {
        assert!(
            std::time::Instant::now() < deadline,
            "export did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    match &a.export {
        ExportState::Done { .. } => {}
        other => panic!("unexpected export state {other:?}"),
    }
    let dec = glyph_media::decode_image_file(&out).unwrap();
    assert_eq!((dec.bitmap.width, dec.bitmap.height), (30, 40));
}

#[test]
fn flow_workspace_runs_and_crop_applies() {
    let mut a = app("bridge-flow");
    a.import_image_bytes("pic.png", &common::sample_png(40, 40))
        .unwrap();
    let img = a.flow.add_node("input.image", 0.0, 0.0).unwrap();
    let style = a.flow.add_node("style.renderer", 100.0, 0.0).unwrap();
    let render = a.flow.add_node("render.style", 200.0, 0.0).unwrap();
    let out = a.flow.add_node("output.image", 300.0, 0.0).unwrap();
    a.flow
        .connect(
            &glyph_flow::Port {
                node: img,
                socket: "image".into(),
            },
            &glyph_flow::Port {
                node: render.clone(),
                socket: "image".into(),
            },
        )
        .unwrap();
    a.flow
        .connect(
            &glyph_flow::Port {
                node: style,
                socket: "style".into(),
            },
            &glyph_flow::Port {
                node: render.clone(),
                socket: "style".into(),
            },
        )
        .unwrap();
    a.flow
        .connect(
            &glyph_flow::Port {
                node: render.clone(),
                socket: "image".into(),
            },
            &glyph_flow::Port {
                node: out,
                socket: "image".into(),
            },
        )
        .unwrap();
    a.run_flow().unwrap();
    assert!(a.flow_error.is_none());
    let crop = glyph_project::Crop {
        w: 0.5,
        h: 0.5,
        ..glyph_project::Crop::default()
    };
    a.set_crop(crop).unwrap();
    assert!(a.preview.is_some());
}
