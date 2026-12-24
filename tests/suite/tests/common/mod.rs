#![allow(dead_code)]
use glyph_core::Bitmap;
use std::path::PathBuf;

pub fn sample_bitmap(w: u32, h: u32) -> Bitmap {
    let mut b = Bitmap::new(w, h, [0, 0, 0, 255]);
    for y in 0..h {
        for x in 0..w {
            let r = (x * 255 / w.max(1)) as u8;
            let g = (y * 255 / h.max(1)) as u8;
            let bl = if (x / 8 + y / 8) % 2 == 0 { 200 } else { 40 };
            b.set(x as i32, y as i32, [r, g, bl, 255]);
        }
    }
    b
}

pub fn sample_png(w: u32, h: u32) -> Vec<u8> {
    glyph_media::encode_png(&sample_bitmap(w, h), None).unwrap()
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "glyph-test-{tag}-{}-{}",
        std::process::id(),
        glyph_gpui_bridge::now_ms()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}
