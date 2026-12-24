//! GLYPH benchmark harness.
//!
//! Run with `cargo run --release -p glyph-bench -- --out benchmarks/results.json`.
//! Prints a Markdown table, writes JSON, and (with `--update-readme`) refreshes
//! the table in `benchmarks/RESULTS.md`.

use glyph_core::{Bitmap, RenderMode, State};
use glyph_effects::grade::Grade;
use glyph_effects::PostFx;
use glyph_export::{CancelToken, ExportOptions, Format};
use glyph_render::pipeline::{self, PipelineInput};
use glyph_render::RenderOptions;
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Serialize, Clone)]
struct ResultRow {
    name: String,
    detail: String,
    runs: usize,
    median_ms: f64,
    p95_ms: f64,
    unit: String,
}

fn sample(w: u32, h: u32) -> Bitmap {
    let mut b = Bitmap::new(w, h, [0, 0, 0, 255]);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            let hsh = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)) >> 24;
            let n = (hsh & 63) as f32;
            b.set(
                x as i32,
                y as i32,
                [
                    ((fx * 200.0 + n) as u8),
                    ((fy * 200.0 + n) as u8),
                    (((1.0 - fx) * 120.0 + (1.0 - fy) * 80.0 + n) as u8),
                    255,
                ],
            );
        }
    }
    b
}

fn stats(mut samples: Vec<f64>) -> (f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = samples.len();
    let median = if n % 2 == 1 {
        samples[n / 2]
    } else {
        (samples[n / 2 - 1] + samples[n / 2]) / 2.0
    };
    let idx = ((n as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(n - 1);
    (median, samples[idx])
}

fn bench(name: &str, detail: &str, unit: &str, runs: usize, mut f: impl FnMut()) -> ResultRow {
    f();
    let mut samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let t = Instant::now();
        f();
        samples.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let (median_ms, p95_ms) = stats(samples);
    ResultRow {
        name: name.to_string(),
        detail: detail.to_string(),
        runs,
        median_ms,
        p95_ms,
        unit: unit.to_string(),
    }
}

fn render(mode: RenderMode, src: &Bitmap, post: &PostFx) -> Bitmap {
    let state = State {
        mode,
        ..Default::default()
    };
    let grade = Grade::default();
    let opts = RenderOptions {
        allow_pro: true,
        ..Default::default()
    };
    pipeline::render(
        src,
        &PipelineInput::new(&state, post, &grade).with_options(opts),
    )
    .unwrap_or_else(|e| panic!("{} failed: {}", mode.id(), e.message))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let update_readme = args.iter().any(|a| a == "--update-readme");

    let mut rows = Vec::new();
    let post = PostFx::new();
    let empty_post = PostFx::new();

    // 1. All 91 render modes at 320x240.
    let src_small = sample(320, 240);
    let mut mode_times = Vec::new();
    for &mode in RenderMode::ALL {
        let t = Instant::now();
        render(mode, &src_small, &empty_post);
        mode_times.push((mode.id().to_string(), t.elapsed().as_secs_f64() * 1000.0));
    }
    mode_times.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let total: f64 = mode_times.iter().map(|m| m.1).sum();
    let (median_all, p95_all) = stats(mode_times.iter().map(|m| m.1).collect());
    rows.push(ResultRow {
        name: "render.all_91_modes".into(),
        detail: "320x240, default params".into(),
        runs: 1,
        median_ms: total,
        p95_ms: p95_all,
        unit: "ms total".into(),
    });
    rows.push(ResultRow {
        name: "render.per_mode_median".into(),
        detail: "320x240, default params".into(),
        runs: 1,
        median_ms: median_all,
        p95_ms: p95_all,
        unit: "ms/mode".into(),
    });
    for (id, ms) in mode_times.iter().take(5) {
        rows.push(ResultRow {
            name: format!("render.slowest.{id}"),
            detail: "320x240, default params".into(),
            runs: 1,
            median_ms: *ms,
            p95_ms: *ms,
            unit: "ms".into(),
        });
    }

    // 2. Full pipeline at 1280x720 for a representative set, 3 runs each.
    let src_hd = sample(1280, 720);
    for id in [
        "characters",
        "block-chars",
        "halftone",
        "pixelsort",
        "shatter",
    ] {
        let Some(mode) = RenderMode::ALL.iter().copied().find(|m| m.id() == id) else {
            continue;
        };
        rows.push(bench(
            &format!("pipeline.{id}"),
            "1280x720, empty post fx",
            "ms",
            3,
            || {
                render(mode, &src_hd, &post);
            },
        ));
    }

    // 3. Still export at 1920x1080.
    let src_fhd = sample(1920, 1080);
    let state = State {
        mode: RenderMode::ALL[0],
        ..Default::default()
    };
    let grade = Grade::default();
    let cancel = CancelToken::new();
    for (format, label) in [
        (Format::Png, "png"),
        (Format::Jpeg, "jpeg"),
        (Format::Webp, "webp"),
    ] {
        let opts = ExportOptions {
            format,
            quality: 90,
            ..Default::default()
        };
        rows.push(bench(
            &format!("export.still.{label}"),
            "1920x1080, 1x",
            "ms",
            2,
            || {
                glyph_export::export_still(
                    &src_fhd,
                    &state,
                    &post,
                    &grade,
                    None,
                    &opts,
                    &mut |_| {},
                    &cancel,
                )
                .expect("still export");
            },
        ));
    }

    // 4. Animated GIF 480x360, 1s at 12 fps.
    let src_sd = sample(480, 360);
    let gif_opts = ExportOptions {
        format: Format::Gif,
        fps: 12.0,
        duration_s: 1.0,
        ..Default::default()
    };
    rows.push(bench("export.gif", "480x360, 1s @12fps", "ms", 1, || {
        glyph_export::export_gif(
            &src_sd,
            &state,
            &post,
            &grade,
            None,
            &gif_opts,
            &mut |_| {},
            &cancel,
        )
        .expect("gif export");
    }));

    // 5. MP4 640x360, 1s at 24 fps (skipped without FFmpeg).
    if glyph_media::require_ffmpeg().is_ok() {
        let src_mp4 = sample(640, 360);
        let mp4_opts = ExportOptions {
            format: Format::Mp4,
            fps: 24.0,
            duration_s: 1.0,
            ..Default::default()
        };
        rows.push(bench("export.mp4", "640x360, 1s @24fps", "ms", 1, || {
            glyph_export::export_video(
                &src_mp4,
                &state,
                &post,
                &grade,
                None,
                &mp4_opts,
                &mut |_| {},
                &cancel,
            )
            .expect("mp4 export");
        }));
    }

    // 6. Post-fx chain: all 16 free effects on 640x360.
    let mut full_post = PostFx::new();
    for key in [
        "advBlur",
        "vignette",
        "scanLines",
        "bloom",
        "charBloom",
        "charChroma",
        "chromatic",
        "rgbSplit",
        "crtCurve",
        "filmGrain",
        "pixelate",
        "halftone",
        "filmDust",
        "noise",
        "sharpen",
        "threshold",
    ] {
        let _ = full_post.enable(key);
    }
    let src_post = sample(640, 360);
    rows.push(bench(
        "pipeline.16_post_fx",
        "640x360, all free effects",
        "ms",
        3,
        || {
            render(RenderMode::ALL[0], &src_post, &full_post);
        },
    ));

    // Print Markdown table.
    println!("| Benchmark | Detail | Runs | Median (ms) | p95 (ms) |");
    println!("|---|---|---:|---:|---:|");
    for r in &rows {
        println!(
            "| {} | {} | {} | {:.2} | {:.2} |",
            r.name, r.detail, r.runs, r.median_ms, r.p95_ms
        );
    }

    if let Some(path) = out {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(&rows).expect("serialize results");
        std::fs::write(&path, json).expect("write results");
        eprintln!("wrote {}", path.display());
    }
    if update_readme {
        let mut md = String::new();
        md.push_str("# GLYPH benchmark results\n\n");
        md.push_str("Generated by `cargo run --release -p glyph-bench -- --out benchmarks/results.json --update-readme`.\n");
        md.push_str("Timings are wall-clock milliseconds measured on the machine that ran the benchmark.\n\n");
        md.push_str(
            "| Benchmark | Detail | Runs | Median (ms) | p95 (ms) |\n|---|---|---:|---:|---:|\n",
        );
        for r in &rows {
            md.push_str(&format!(
                "| {} | {} | {} | {:.2} | {:.2} |\n",
                r.name, r.detail, r.runs, r.median_ms, r.p95_ms
            ));
        }
        std::fs::write("benchmarks/RESULTS.md", md).expect("write RESULTS.md");
    }
}
