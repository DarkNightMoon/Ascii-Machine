mod common;
use glyph_media::*;

#[test]
fn png_roundtrip_and_recipe_chunk() {
    let bmp = common::sample_bitmap(40, 30);
    let png = encode_png(&bmp, Some("recipe:v1:abc")).unwrap();
    let dec = decode_image(&png).unwrap();
    assert_eq!((dec.bitmap.width, dec.bitmap.height), (40, 30));
    assert_eq!(dec.bitmap.data, bmp.data);
    assert_eq!(dec.recipe.as_deref(), Some("recipe:v1:abc"));
    assert_eq!(png_recipe(&png).as_deref(), Some("recipe:v1:abc"));
}

#[test]
fn still_encoders() {
    let bmp = common::sample_bitmap(32, 24);
    for (fmt, magic) in [
        ("jpeg", &[0xFFu8, 0xD8][..]),
        ("webp", b"RIFF"),
        ("bmp", b"BM"),
        ("tiff", b"II"),
        ("png", &[0x89, b'P', b'N', b'G'][..]),
    ] {
        let bytes = encode_still(&bmp, fmt, 80).unwrap();
        assert!(bytes.starts_with(magic), "{fmt} magic mismatch");
        let dec = decode_image(&bytes).unwrap();
        assert_eq!((dec.bitmap.width, dec.bitmap.height), (32, 24));
    }
    assert!(encode_still(&bmp, "gif", 80).is_err());
}

#[test]
fn rejects_unsupported_and_oversized_images() {
    let e = decode_image(b"hello world, not an image").unwrap_err();
    assert_eq!(e.code, glyph_core::codes::MEDIA_UNSUPPORTED_FORMAT);
    assert!(image_info(&common::sample_png(10, 10)).is_ok());
}

#[test]
fn still_dimension_ceiling() {
    let big = glyph_core::Bitmap::new(16_385, 1, [0, 0, 0, 255]);
    let e = encode_png(&big, None).unwrap_err();
    assert_eq!(e.code, glyph_core::codes::EXPORT_SOURCE_TOO_LARGE);
}

#[test]
fn ffmpeg_is_bundled() {
    assert!(
        ffmpeg_path().is_some(),
        "expected FFmpeg in .tools/ffmpeg/bin or PATH"
    );
}

#[test]
fn parse_ffmpeg_output() {
    let s = "  Duration: 00:00:03.50, start: 0.000000, bitrate: 400 kb/s\n  Stream #0:0: Video: h264 (High), yuv420p(progressive), 640x360, 30 fps, 30 tbr, 15360 tbn\n  Stream #0:1: Audio: aac (LC), 44100 Hz, stereo, fltp, 128 kb/s\n";
    let info = parse_ffmpeg_stdout(s, 123, "a.mp4").unwrap();
    assert_eq!((info.width, info.height), (640, 360));
    assert!((info.fps - 30.0).abs() < 0.01);
    assert!((info.duration - 3.5).abs() < 1e-6);
    assert_eq!(info.video_codec, "h264");
    assert_eq!(info.audio.as_ref().unwrap().channels, 2);
    assert_eq!(info.audio.as_ref().unwrap().sample_rate, 44100);
    assert_eq!(info.frame_at(0.0), 0);
    assert_eq!(info.frame_at(1.0), 30);
    assert!(parse_ffmpeg_stdout("garbage", 0, "x").is_err());
}

#[test]
fn video_probe_frame_decode_and_playback() {
    if ffmpeg_path().is_none() {
        return;
    }
    let dir = common::temp_dir("video");
    let path = dir.join("clip.mp4");
    let ff = require_ffmpeg().unwrap();
    let st = std::process::Command::new(ff)
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=160x120:rate=10:duration=1",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&path)
        .status()
        .unwrap();
    assert!(st.success());
    let info = probe(&path).unwrap();
    assert_eq!((info.width, info.height), (160, 120));
    assert!((info.fps - 10.0).abs() < 0.1);
    assert!((info.duration - 1.0).abs() < 0.2);
    let frame = decode_frame(&path, 0.0).unwrap();
    assert_eq!((frame.width, frame.height), (160, 120));
    let bad = dir.join("bad.mp4");
    std::fs::write(&bad, b"not a video").unwrap();
    assert!(probe(&bad).is_err());
    let wrong_ext = dir.join("clip.txt");
    assert_eq!(
        validate_video_file(&wrong_ext).unwrap_err().code,
        glyph_core::codes::MEDIA_UNSUPPORTED_FORMAT
    );

    let mut src = VideoSource::open(&path).unwrap();
    assert_eq!(src.playback.current_frame(), 0);
    let f0 = src.current_frame().unwrap();
    let f0b = src.frame(0).unwrap();
    assert!(src.cache.len() == 1);
    assert_eq!(f0.data, f0b.data);
    src.playback.play();
    assert_eq!(src.playback.time, 0.0);
    src.playback.advance(0.25);
    assert_eq!(src.playback.current_frame(), 2);
    src.playback.step(1);
    assert_eq!(src.playback.current_frame(), 3);
    src.playback.seek(5.0);
    assert!(src.playback.time <= info.duration);
    assert!(src.playback.set_speed(0.0).is_err());
    src.playback.set_speed(2.0).unwrap();
    let thumbs = src.thumbnails(4).unwrap();
    assert_eq!(thumbs.len(), 4);
}

#[test]
fn frame_cache_evicts_least_recently_used() {
    let mut c = FrameCache::new(200);
    let a = std::sync::Arc::new(glyph_core::Bitmap::new(5, 5, [0, 0, 0, 255])); // 100 bytes
    c.insert(0, a.clone()).unwrap();
    c.insert(1, a.clone()).unwrap();
    assert_eq!(c.len(), 2);
    assert!(c.get(0).is_some());
    c.insert(2, a.clone()).unwrap();
    assert_eq!(c.len(), 2);
    assert!(c.get(1).is_none());
    assert!(c.get(0).is_some());
    assert!(c.get(2).is_some());
    let huge = std::sync::Arc::new(glyph_core::Bitmap::new(50, 50, [0, 0, 0, 255]));
    assert!(c.insert(3, huge).is_err());
}
