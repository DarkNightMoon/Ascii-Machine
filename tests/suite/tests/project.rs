mod common;
use glyph_project::*;

#[test]
fn document_roundtrip_with_embedded_asset() {
    let mut doc = Document::new("Poster", "now");
    let png = common::sample_png(32, 24);
    doc.embed_png("src.png", png.clone(), 32, 24);
    doc.params.insert("contrast".into(), serde_json::json!(40));
    let bytes = encode(&doc).unwrap();
    let back = decode(&bytes).unwrap();
    assert_eq!(back.meta.name, "Poster");
    assert_eq!(back.source.dimensions(), (32, 24));
    assert_eq!(back.source_bytes().unwrap(), png);
    assert_eq!(back.params, doc.params);
}

#[test]
fn damaged_and_truncated_files_are_rejected() {
    let mut doc = Document::new("x", "now");
    doc.embed_png("a.png", common::sample_png(8, 8), 8, 8);
    let mut bytes = encode(&doc).unwrap();
    let n = bytes.len();
    bytes[n - 10] ^= 0xFF;
    let err = decode(&bytes).unwrap_err();
    assert_eq!(err.code, glyph_core::codes::RECIPE_MALFORMED);
    let full = encode(&doc).unwrap();
    assert!(decode(&full[..full.len() / 2]).is_err());
    assert!(decode(b"not a project at all").is_err());
    assert!(decode(&[]).is_err());
    let mut newer = full.clone();
    newer[9] = 99;
    assert!(decode(&newer).is_err());
}

#[test]
fn save_open_recents_and_bak_recovery() {
    let dir = common::temp_dir("proj");
    let store = ProjectStore::new(dir.join("data"));
    let mut doc = Document::new("Scene", "now");
    doc.embed_png("s.png", common::sample_png(16, 16), 16, 16);
    let p = dir.join("scene.glyphproj");
    store.save(&p, &mut doc).unwrap();
    doc.meta.name = "Scene v2".into();
    store.save(&p, &mut doc).unwrap();
    let out = store.open(&p).unwrap();
    assert!(!out.recovered);
    assert_eq!(out.document.meta.name, "Scene v2");
    assert_eq!(store.existing_recents().len(), 1);
    // Corrupt the main file; open falls back to the .bak copy.
    let mut raw = std::fs::read(&p).unwrap();
    let m = raw.len();
    raw[m - 1] ^= 0x55;
    std::fs::write(&p, raw).unwrap();
    let out = store.open(&p).unwrap();
    assert!(out.recovered);
    assert_eq!(out.document.meta.name, "Scene");
}

#[test]
fn autosave_recovery_and_crash_flag() {
    let dir = common::temp_dir("recover");
    let store = ProjectStore::new(dir.clone());
    assert!(!store.crashed_last_run());
    store.begin_session().unwrap();
    assert!(store.crashed_last_run());
    let p = dir.join("wip.glyphproj");
    let mut doc = Document::new("WIP", "now");
    doc.embed_png("s.png", common::sample_png(8, 8), 8, 8);
    store.autosave(Some(&p), &mut doc).unwrap();
    let recovered = store.recover(Some(&p)).unwrap().unwrap();
    assert_eq!(recovered.meta.name, "WIP");
    assert_eq!(store.list_recovery().len(), 1);
    store.clear_recovery(Some(&p));
    assert!(store.recover(Some(&p)).unwrap().is_none());
    store.mark_clean_exit();
    assert!(!store.crashed_last_run());
}

#[test]
fn migration_from_v0() {
    let v = serde_json::json!({ "version": 0, "mode": "dither", "params": { "contrast": 10 } });
    let doc = migrate(v).unwrap();
    assert_eq!(doc.mode, "dither");
    assert_eq!(doc.meta.version, 1);
    let future = serde_json::json!({ "version": 99 });
    assert_eq!(
        migrate(future).unwrap_err().code,
        glyph_core::codes::RECIPE_NEEDS_NEWER_VERSION
    );
}

#[test]
fn crop_validation() {
    let mut c = Crop::default();
    assert!(c.is_identity());
    c.x = 0.6;
    c.w = 0.6;
    assert!(c.validate().is_err());
    c.x = 0.0;
    c.rotation = 45;
    assert!(c.validate().is_err());
    c.rotation = 90;
    assert!(c.validate().is_ok());
}

#[test]
fn crop_applies_region_rotation_and_flip() {
    use glyph_core::Bitmap;
    let mut src = Bitmap::new(4, 2, [0, 0, 0, 255]);
    src.set(0, 0, [255, 0, 0, 255]);
    src.set(3, 0, [0, 255, 0, 255]);
    src.set(0, 1, [0, 0, 255, 255]);
    // Crop the left half: 2x2 with red top-left and blue bottom-left.
    let c = Crop {
        w: 0.5,
        ..Default::default()
    };
    let half = c.apply(&src);
    assert_eq!((half.width, half.height), (2, 2));
    assert_eq!(half.get(0, 0), [255, 0, 0, 255]);
    assert_eq!(half.get(0, 1), [0, 0, 255, 255]);
    assert_eq!(half.get(1, 0), [0, 0, 0, 255]);
    // Clockwise rotation moves the bottom-left pixel to the top-left.
    let rot = Crop {
        w: 0.5,
        rotation: 90,
        ..Default::default()
    }
    .apply(&src);
    assert_eq!((rot.width, rot.height), (2, 2));
    assert_eq!(rot.get(0, 0), [0, 0, 255, 255]);
    assert_eq!(rot.get(1, 0), [255, 0, 0, 255]);
    // Horizontal flip swaps the two top pixels of the full source.
    let flipped = Crop {
        flip_h: true,
        ..Default::default()
    }
    .apply(&src);
    assert_eq!(flipped.get(0, 0), [0, 255, 0, 255]);
    assert_eq!(flipped.get(3, 0), [255, 0, 0, 255]);
}
