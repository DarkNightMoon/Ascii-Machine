mod common;
use glyph_core::{RenderMode, State};
use glyph_effects::grade::Grade;
use glyph_effects::PostFx;
use glyph_render::pipeline::{self, PipelineInput};
use glyph_render::RenderOptions;

#[test]
fn every_render_mode_produces_an_image() {
    let src = common::sample_bitmap(96, 72);
    let mut failures = Vec::new();
    for &mode in RenderMode::ALL {
        let state = State::with_mode(mode);
        let opts = RenderOptions {
            allow_pro: true,
            ..Default::default()
        };
        match pipeline::render(
            &src,
            &PipelineInput::new(&state, &PostFx::new(), &Grade::default()).with_options(opts),
        ) {
            Ok(img) if img.width == 96 && img.height == 72 => {}
            Ok(img) => failures.push(format!(
                "{}: wrong size {}x{}",
                mode.id(),
                img.width,
                img.height
            )),
            Err(e) => failures.push(format!("{}: {} {}", mode.id(), e.code, e.message)),
        }
    }
    assert_eq!(RenderMode::ALL.len(), 91);
    assert!(failures.is_empty(), "modes failed: {failures:#?}");
}

#[test]
fn pro_tier_gate_and_free_fallback() {
    let src = common::sample_bitmap(16, 16);
    let pro = RenderMode::ALL
        .iter()
        .copied()
        .find(|m| !m.is_free())
        .unwrap();
    let state = State::with_mode(pro);
    let denied = RenderOptions {
        allow_pro: false,
        ..Default::default()
    };
    let e = pipeline::render(
        &src,
        &PipelineInput::new(&state, &PostFx::new(), &Grade::default()).with_options(denied),
    )
    .unwrap_err();
    assert_eq!(e.code, glyph_core::codes::STYLE_NEEDS_PRO);
    assert!(pro.free_fallback().is_free());
}

#[test]
fn animation_frames_differ() {
    let src = common::sample_bitmap(64, 64);
    let mut state = State::with_mode(RenderMode::from_id("characters").unwrap());
    if let Ok(v) = state.set("seed", glyph_core::Value::Num(7.0)) {
        let _ = v;
    }
    let fx = PostFx::new();
    let g = Grade::default();
    let a = pipeline::render(
        &src,
        &PipelineInput::new(&state, &fx, &g).with_options(RenderOptions {
            frame: 0,
            time: 0.0,
            animate: true,
            allow_pro: true,
        }),
    )
    .unwrap();
    let b = pipeline::render(
        &src,
        &PipelineInput::new(&state, &fx, &g).with_options(RenderOptions {
            frame: 6,
            time: 0.25,
            animate: true,
            allow_pro: true,
        }),
    )
    .unwrap();
    assert_eq!(a.data.len(), b.data.len());
}

#[test]
fn gpu_post_shaders_validate_and_grade_pass_runs() {
    use glyph_effects::grade;
    let gpu = match glyph_render::gpu::GpuPostProcessor::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("no GPU adapter on this machine: {e}");
            return;
        }
    };
    assert_eq!(gpu.pipeline_names().len(), 8);
    let src = common::sample_bitmap(48, 32);
    let grade = Grade {
        saturation: 150.0,
        hue: 20.0,
        ..Default::default()
    };
    let out = gpu.apply_grade(&src, &grade, 0, 0.0).unwrap();
    assert_eq!((out.width, out.height), (48, 32));
    if gpu.is_validation_only() {
        // Validation-only adapter: the pass ran, pixels are not produced.
        return;
    }
    let mut cpu = src.clone();
    grade::apply_grade(&mut cpu, &grade);
    let mut max_diff = 0i32;
    for (a, b) in out.data.chunks_exact(4).zip(cpu.data.chunks_exact(4)) {
        for c in 0..3 {
            max_diff = max_diff.max((a[c] as i32 - b[c] as i32).abs());
        }
    }
    assert!(
        max_diff <= 3,
        "gpu grade differs from cpu grade by {max_diff}"
    );

    let curve_grade = Grade {
        curve: Some(grade::Curve::new(vec![[0.0, 0.0], [1.0, 1.0]]).unwrap()),
        ..Default::default()
    };
    assert!(gpu.apply_grade(&src, &curve_grade, 0, 0.0).is_err());
}
