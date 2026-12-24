//! End-to-end render pipeline: overlay + source pre-grade -> style render ->
//! post effects -> grade (levels, curves, HSL) -> text layer.
//!
//! Order follows the reference pipeline: colour overlay, brightness/contrast
//! on the source, style, per-glyph character effects (inside the style pass),
//! then the ordered frame-effect passes, Levels/Curves, and finally the text
//! layer on top.

use crate::helpers::{clamp01, mix};
use crate::{render_style, CharFxParams, RenderOptions};
use glyph_core::Bitmap;
use glyph_core::{clamp_u8, Crop, GlyphError, GlyphResult, State};
use glyph_effects::grade::{apply_grade, apply_overlay, draw_text_layer, Grade, TextLayer};
use glyph_effects::{FxContext, PostFx};

/// Everything a render needs besides the source image.
pub struct PipelineInput<'a> {
    pub state: &'a State,
    pub post: &'a PostFx,
    pub grade: &'a Grade,
    pub text: Option<&'a TextLayer>,
    pub crop: Crop,
    /// Optional GPU post processor; when present the final grade runs on the
    /// GPU instead of the CPU (curves fall back to CPU).
    pub gpu: Option<&'a crate::gpu::GpuPostProcessor>,
    pub options: RenderOptions,
}

impl<'a> PipelineInput<'a> {
    pub fn new(state: &'a State, post: &'a PostFx, grade: &'a Grade) -> Self {
        Self {
            state,
            post,
            grade,
            text: None,
            crop: Crop::default(),
            gpu: None,
            options: RenderOptions::default(),
        }
    }
    pub fn with_crop(mut self, crop: Crop) -> Self {
        self.crop = crop;
        self
    }
    pub fn with_gpu(mut self, gpu: &'a crate::gpu::GpuPostProcessor) -> Self {
        self.gpu = Some(gpu);
        self
    }
    pub fn with_options(mut self, options: RenderOptions) -> Self {
        self.options = options;
        self
    }
    pub fn with_text(mut self, text: Option<&'a TextLayer>) -> Self {
        self.text = text;
        self
    }
}

/// Reject a Pro style or Pro effect when the caller is not allowed to render it.
pub fn check_tier(state: &State, post: &PostFx, allow_pro: bool) -> GlyphResult<()> {
    if !allow_pro && !state.mode.is_free() {
        return Err(GlyphError::style_needs_pro(true));
    }
    post.check_tier(allow_pro)?;
    Ok(())
}

/// Source pre-grade: the style's own image adjustments (brightness, contrast,
/// saturation, hue shift, gamma) and the colour overlay from the grade block.
pub fn preprocess_source(src: &Bitmap, state: &State, grade: &Grade) -> Bitmap {
    let mut out = src.clone();
    apply_overlay(&mut out, grade);
    let brightness = state.f32("brightness") / 100.0;
    let contrast = (state.f32("contrast") / 100.0).max(0.0);
    let saturation = (state.f32("saturation") / 100.0).max(0.0);
    let hue = state.f32("hueShift");
    let gamma = state.f32("gamma").max(0.05);
    let invert = state.bool("invertImage");
    let neutral = brightness.abs() < 1e-3
        && (contrast - 1.0).abs() < 1e-3
        && (saturation - 1.0).abs() < 1e-3
        && hue.abs() < 1e-3
        && (gamma - 1.0).abs() < 1e-3
        && !invert;
    if neutral {
        return out;
    }
    for px in out.data.chunks_exact_mut(4) {
        let mut r = px[0] as f32 / 255.0;
        let mut g = px[1] as f32 / 255.0;
        let mut b = px[2] as f32 / 255.0;
        if (saturation - 1.0).abs() > 1e-3 || hue.abs() > 1e-3 {
            let (h, s, v) = glyph_core::rgb_to_hsv(
                (r * 255.0 + 0.5) as u8,
                (g * 255.0 + 0.5) as u8,
                (b * 255.0 + 0.5) as u8,
            );
            let h2 = (h + hue).rem_euclid(360.0);
            let s2 = (s * saturation).clamp(0.0, 1.0);
            let rgb = glyph_core::hsv_to_rgb(h2, s2, v);
            r = rgb[0] as f32 / 255.0;
            g = rgb[1] as f32 / 255.0;
            b = rgb[2] as f32 / 255.0;
        }
        r = ((r - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0);
        g = ((g - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0);
        b = ((b - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0);
        if (gamma - 1.0).abs() > 1e-3 {
            let inv_g = 1.0 / gamma;
            r = clamp01(r).powf(inv_g);
            g = clamp01(g).powf(inv_g);
            b = clamp01(b).powf(inv_g);
        }
        if invert {
            r = 1.0 - r;
            g = 1.0 - g;
            b = 1.0 - b;
        }
        px[0] = clamp_u8(r * 255.0);
        px[1] = clamp_u8(g * 255.0);
        px[2] = clamp_u8(b * 255.0);
    }
    let _ = mix;
    out
}

/// Render the full pipeline. Tier is checked first so a Pro request fails
/// cleanly instead of rendering a partial image.
pub fn render(src: &Bitmap, input: &PipelineInput<'_>) -> GlyphResult<Bitmap> {
    let opts = input.options;
    check_tier(input.state, input.post, opts.allow_pro)?;
    let cropped = input.crop.apply(src);
    let prepared = preprocess_source(&cropped, input.state, input.grade);
    let cfx = CharFxParams::from_post(input.post);
    let mut out = render_style(&prepared, input.state, opts, cfx);
    let fx_ctx = FxContext::new(out.width, out.height, opts.frame, opts.time);
    glyph_effects::apply_post_fx(&mut out, input.post, &fx_ctx, opts.allow_pro)?;
    let mut graded = false;
    if let Some(gpu) = input.gpu {
        if let Ok(img) = gpu.apply_grade(&out, input.grade, opts.frame, opts.time) {
            out = img;
            graded = true;
        }
    }
    if !graded {
        apply_grade(&mut out, input.grade);
    }
    if let Some(t) = input.text {
        draw_text_layer(&mut out, t);
    }
    Ok(out)
}

/// Convenience: render with a fresh empty post/grade state (style only, no
/// post effects). Kept for callers that only need the style pass.
pub fn render_style_only(src: &Bitmap, state: &State, opts: RenderOptions) -> GlyphResult<Bitmap> {
    if !opts.allow_pro && !state.mode.is_free() {
        return Err(GlyphError::style_needs_pro(true));
    }
    Ok(render_style(src, state, opts, CharFxParams::default()))
}
