//! Golden-image regression tests: every render mode is run over a fixed test
//! card and compared pixel-by-pixel with the reference PNG in `tests/golden/`.
//!
//! Regenerate references after an intentional rendering change with:
//!   GLYPH_UPDATE_GOLDEN=1 cargo test -p glyph-tests --test golden

mod common;
use glyph_core::{Bitmap, RenderMode, State};
use glyph_effects::grade::Grade;
use glyph_effects::PostFx;
use glyph_render::pipeline::{self, PipelineInput};
use glyph_render::RenderOptions;
use std::path::PathBuf;

const W: u32 = 64;
const H: u32 = 48;

/// Deterministic test card with a colour ramp, a dark/bright checker band and
/// a diagonal edge so every render family (ASCII, halftone, glitch, glass,
/// material...) has distinct features to respond to.
fn test_card() -> Bitmap {
    let mut b = Bitmap::new(W, H, [0, 0, 0, 255]);
    for y in 0..H {
        for x in 0..W {
            let fx = x as f32 / W as f32;
            let fy = y as f32 / H as f32;
            let mut r = (fx * 255.0) as u8;
            let mut g = (fy * 255.0) as u8;
            let mut bl = (((1.0 - fx) * 0.5 + (1.0 - fy) * 0.5) * 255.0) as u8;
            if (8..16).contains(&y) && (x / 4) % 2 == 0 {
                r = 240;
                g = 240;
                bl = 240;
            }
            if (8..16).contains(&y) && (x / 4) % 2 == 1 {
                r = 16;
                g = 16;
                bl = 16;
            }
            if x + y > (W + H) * 3 / 4 {
                r = r / 2 + 64;
                g = g / 2 + 32;
                bl = bl / 2 + 96;
            }
            // Bright pseudo-random speckle band: unsorted luma runs for the
            // pixel-sort family, fine detail for halftone and pixel modes.
            if (20..36).contains(&y) && (6..58).contains(&x) {
                let mut h = (x.wrapping_mul(2654435761)) ^ (y.wrapping_mul(40503)) ^ 0x9e37_79b9;
                h ^= h >> 13;
                h = h.wrapping_mul(0x5bd1_e995);
                h ^= h >> 15;
                let n = (h & 0xff) as u16;
                if (h & 0x100) != 0 {
                    r = (150 + (n >> 1)) as u8;
                    g = (140 + (n >> 2)) as u8;
                    bl = (120 + (n >> 2)) as u8;
                } else {
                    r = (40 + (n >> 3)) as u8;
                    g = (30 + (n >> 3)) as u8;
                    bl = (60 + (n >> 3)) as u8;
                }
            }
            b.set(x as i32, y as i32, [r, g, bl, 255]);
        }
    }
    b
}

fn golden_dir() -> PathBuf {
    common::repo_root().join("tests/golden")
}

fn golden_path(mode: RenderMode) -> PathBuf {
    golden_dir().join(format!("{}.png", mode.id()))
}

fn render_mode(mode: RenderMode) -> Bitmap {
    let src = test_card();
    let state = State {
        mode,
        ..Default::default()
    };
    let post = PostFx::new();
    let grade = Grade::default();
    let opts = RenderOptions {
        allow_pro: true,
        ..Default::default()
    };
    pipeline::render(
        &src,
        &PipelineInput::new(&state, &post, &grade).with_options(opts),
    )
    .unwrap_or_else(|e| panic!("{} failed: {}", mode.id(), e.message))
}

fn png_bytes(bmp: &Bitmap) -> Vec<u8> {
    glyph_media::encode_png(bmp, None).unwrap()
}

#[test]
fn golden_images_match_reference() {
    let update = std::env::var("GLYPH_UPDATE_GOLDEN").is_ok_and(|v| v == "1");
    let dir = golden_dir();
    if update {
        std::fs::create_dir_all(&dir).unwrap();
    }
    let mut missing = Vec::new();
    let mut mismatched = Vec::new();
    for &mode in RenderMode::ALL {
        let img = render_mode(mode);
        assert_eq!((img.width, img.height), (W, H), "{}", mode.id());
        let path = golden_path(mode);
        if update || !path.exists() {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, png_bytes(&img)).unwrap();
            if !update {
                missing.push(mode.id());
            }
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let reference = glyph_media::decode_image(&bytes).unwrap().bitmap;
        assert_eq!(
            (reference.width, reference.height),
            (W, H),
            "golden dimensions for {}",
            mode.id()
        );
        let (mut sum, mut max) = (0u64, 0u32);
        let n = (W * H * 4) as u64;
        for (a, b) in img.data.iter().zip(reference.data.iter()) {
            let d = (*a as i32 - *b as i32).unsigned_abs();
            sum += d as u64;
            max = max.max(d);
        }
        let mean = sum as f64 / n as f64;
        if mean > 1.5 || max > 24 {
            mismatched.push(format!("{} (mean {mean:.2}, max {max})", mode.id()));
        }
    }
    assert!(
        missing.is_empty(),
        "missing golden references (run with GLYPH_UPDATE_GOLDEN=1 to create them): {missing:?}"
    );
    assert!(
        mismatched.is_empty(),
        "renders differ from golden references: {mismatched:?}"
    );
}

#[test]
fn golden_directory_matches_mode_catalogue() {
    let dir = golden_dir();
    if !dir.exists() {
        return;
    }
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_suffix(".png").map(str::to_string)
        })
        .collect();
    on_disk.sort();
    let mut expected: Vec<String> = RenderMode::ALL.iter().map(|m| m.id().to_string()).collect();
    expected.sort();
    assert_eq!(
        on_disk, expected,
        "tests/golden must hold exactly one PNG per render mode"
    );
}

#[test]
fn golden_renders_are_distinct_and_not_flat() {
    use std::collections::{HashMap, HashSet};
    let mut seen: HashMap<u64, Vec<&'static str>> = HashMap::new();
    let mut flat = Vec::new();
    for &mode in RenderMode::ALL {
        let img = render_mode(mode);
        let mut hash = 0xcbf29ce484222325u64;
        for &b in &img.data {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        seen.entry(hash).or_default().push(mode.id());
        let first = img.data.get(0..4).unwrap_or(&[]);
        if img.data.chunks_exact(4).all(|p| p == first) {
            flat.push(mode.id());
        }
    }
    let duplicate_groups: Vec<&Vec<&'static str>> = seen.values().filter(|v| v.len() > 1).collect();
    assert!(
        duplicate_groups.len() <= 2,
        "too many render modes produce identical images: {duplicate_groups:?}"
    );
    assert!(
        flat.len() <= 2,
        "render modes produced a single flat colour: {flat:?}"
    );
    let _ = HashSet::<u8>::new();
}
