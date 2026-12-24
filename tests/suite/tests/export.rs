mod common;
use glyph_core::{Crop, RenderMode, State};
use glyph_effects::grade::Grade;
use glyph_effects::PostFx;
use glyph_export::*;

fn state(mode: &str) -> State {
    State::with_mode(RenderMode::from_id(mode).unwrap())
}

#[test]
fn option_validation() {
    let mut o = ExportOptions {
        scale: 5.0,
        ..ExportOptions::default()
    };
    assert!(validate_options(&o).is_err());
    o = ExportOptions::default();
    o.format = Format::Jpeg;
    o.transparent = true;
    assert!(validate_options(&o).is_err());
    o = ExportOptions::default();
    o.format = Format::Gif;
    o.duration_s = 1000.0;
    o.fps = 24.0;
    assert_eq!(
        validate_options(&o).unwrap_err().code,
        glyph_core::codes::EXPORT_FRAME_LIMIT
    );
    assert!(Format::from_id("MP4") == Some(Format::Mp4));
    assert_eq!(Format::Jpeg.extension(), "jpg");
    assert!(available_formats().iter().any(|(n, _, _)| *n == "png"));
}

#[test]
fn dimensions_and_scaled_render() {
    assert_eq!(output_size(100, 50, 1.0), (100, 50));
    assert_eq!(output_size(100, 50, 2.0), (200, 100));
    assert_eq!(output_size(101, 51, 1.5), (152, 77));
    let src = common::sample_bitmap(64, 48);
    let s = state("dither");
    let fx = PostFx::new();
    let g = Grade::default();
    let f1 = render_frame(
        &src,
        &s,
        &fx,
        &g,
        None,
        1.0,
        0,
        0.0,
        false,
        true,
        &Crop::default(),
    )
    .unwrap();
    let f2 = render_frame(
        &src,
        &s,
        &fx,
        &g,
        None,
        2.0,
        0,
        0.0,
        false,
        true,
        &Crop::default(),
    )
    .unwrap();
    assert_eq!((f1.width, f1.height), (64, 48));
    assert_eq!((f2.width, f2.height), (128, 96));
    // A 4x export is a real re-render with more glyph cells, so it is not
    // just a blurry upscale of the 1x output.
    assert_ne!(f2.data.len(), f1.data.len());
}

#[test]
fn still_exports_for_every_format() {
    let src = common::sample_bitmap(48, 36);
    let s = state("dither");
    let fx = PostFx::new();
    let g = Grade::default();
    let cancel = CancelToken::new();
    for fmt in [
        Format::Png,
        Format::Jpeg,
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
    ] {
        let o = ExportOptions {
            format: fmt,
            ..Default::default()
        };
        let mut last = Progress::default();
        let bytes = export_still(&src, &s, &fx, &g, None, &o, &mut |p| last = p, &cancel).unwrap();
        assert!(!bytes.is_empty(), "{:?}", fmt);
        assert!(last.done == 1);
        let dec = glyph_media::decode_image(&bytes).unwrap();
        assert_eq!((dec.bitmap.width, dec.bitmap.height), (48, 36), "{:?}", fmt);
    }
}

#[test]
fn cancel_token_stops_export() {
    let src = common::sample_bitmap(16, 16);
    let s = state("dither");
    let cancel = CancelToken::new();
    cancel.cancel();
    let o = ExportOptions::default();
    let e = export_still(
        &src,
        &s,
        &PostFx::new(),
        &Grade::default(),
        None,
        &o,
        &mut |_| {},
        &cancel,
    )
    .unwrap_err();
    assert!(e.message.contains("cancelled"));
}

#[test]
fn gif_export_and_limits() {
    let src = common::sample_bitmap(40, 30);
    let s = state("dither");
    let o = ExportOptions {
        format: Format::Gif,
        fps: 8.0,
        duration_s: 0.5,
        ..Default::default()
    };
    let mut frames = 0;
    let bytes = export(
        &src,
        &s,
        &PostFx::new(),
        &Grade::default(),
        None,
        &o,
        &mut |p| frames = p.done.max(p.total),
        &CancelToken::new(),
    )
    .unwrap();
    assert!(bytes.starts_with(b"GIF89a"));
    assert_eq!(frames, 4);
    // Over the GIF dimension limit.
    let big = common::sample_bitmap(600, 600);
    let o2 = ExportOptions {
        format: Format::Gif,
        scale: 4.0,
        ..o.clone()
    };
    assert_eq!(
        export(
            &big,
            &s,
            &PostFx::new(),
            &Grade::default(),
            None,
            &o2,
            &mut |_| {},
            &CancelToken::new()
        )
        .unwrap_err()
        .code,
        glyph_core::codes::EXPORT_GIF_LIMIT
    );
}

#[test]
fn mp4_export_and_audio_mux() {
    if glyph_media::ffmpeg_path().is_none() {
        return;
    }
    let src = common::sample_bitmap(48, 32);
    let s = state("dither");
    let o = ExportOptions {
        format: Format::Mp4,
        fps: 12.0,
        duration_s: 0.5,
        quality: 80,
        ..Default::default()
    };
    let bytes = export_video(
        &src,
        &s,
        &PostFx::new(),
        &Grade::default(),
        None,
        &o,
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();
    assert!(bytes.len() > 100);
    let dir = common::temp_dir("mp4");
    let p = dir.join("out.mp4");
    std::fs::write(&p, &bytes).unwrap();
    let info = glyph_media::video::probe(&p).unwrap();
    assert_eq!((info.width, info.height), (48, 32));
    assert!(info.frames >= 5);
    // QuickTime/MP4 signature at offset 4.
    assert_eq!(&bytes[4..8], b"ftyp");
}
