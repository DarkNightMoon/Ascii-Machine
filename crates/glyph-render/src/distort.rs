//! Distort and blur/focus render modes. The heavy lifting lives in
//! `glyph-effects` (warps and blurs); this module maps style parameters onto
//! those kernels and applies the state's colour handling.

use crate::helpers::paint_color;
use crate::RCtx;
use glyph_core::{Bitmap, State};
use glyph_effects::blurs;
use glyph_effects::warps::{self, EdgeMode};

fn finish(src: &Bitmap, out: Bitmap, st: &State) -> Bitmap {
    if st.str("colorMode") == "image" && st.f32("saturation") == 100.0 && st.f32("hueShift") == 0.0
    {
        return out;
    }
    let mut res = Bitmap::new(out.width, out.height, [0, 0, 0, 0]);
    for y in 0..out.height {
        for x in 0..out.width {
            let c = out.get_u(x, y);
            res.set(x as i32, y as i32, paint_color(st, c, None));
        }
    }
    let _ = src;
    res
}

#[inline]
fn radius_px(st: &State, ctx: &RCtx) -> f32 {
    (st.f32("radius") / 100.0) * ctx.w.min(ctx.h) as f32 * 0.5
}

pub fn smudge(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let strength = st.f32("strength") / 100.0;
    let r = (st.f32("radius") / 100.0) * ctx.w.min(ctx.h) as f32 * 0.25;
    let seed = st.i32("seed") as u32 + 1;
    let phase = ctx.phase(st.f32("animSpeed")) * ctx.t();
    let out = warps::warp_smudge(src, strength, r.max(1.0), seed, phase);
    finish(src, out, st)
}

pub fn pinch(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let cx = st.f32("centerX") / 100.0 * ctx.w as f32;
    let cy = st.f32("centerY") / 100.0 * ctx.h as f32;
    let amt = (st.f32("amount") / 100.0).clamp(-0.95, 0.95);
    let out = warps::warp_pinch(
        src,
        cx,
        cy,
        radius_px(st, ctx).max(2.0),
        amt,
        EdgeMode::Clamp,
    );
    finish(src, out, st)
}

pub fn spherize(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let cx = st.f32("centerX") / 100.0 * ctx.w as f32;
    let cy = st.f32("centerY") / 100.0 * ctx.h as f32;
    let amt = (st.f32("amount") / 100.0).clamp(-0.98, 0.98);
    let out = warps::warp_spherize(
        src,
        cx,
        cy,
        radius_px(st, ctx).max(2.0),
        amt,
        EdgeMode::Clamp,
    );
    finish(src, out, st)
}

pub fn twirl(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let cx = st.f32("centerX") / 100.0 * ctx.w as f32;
    let cy = st.f32("centerY") / 100.0 * ctx.h as f32;
    let angle = st.f32("twist");
    let out = warps::warp_twirl(
        src,
        cx,
        cy,
        radius_px(st, ctx).max(2.0),
        angle,
        EdgeMode::Clamp,
    );
    finish(src, out, st)
}

/// Mode `ripple` — labelled "ZigZag" in the catalogue: sawtooth rows.
pub fn zigzag_saw(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let amp = (st.f32("amount").abs() / 100.0) * st.f32("wavelength") * ctx.scale() * 1.6;
    let wl = (st.f32("wavelength") * ctx.scale()).max(1.0);
    let phase = ctx.t() * ctx.phase(st.f32("animSpeed")) * 4.0 + st.f32("amount") * 0.02;
    let out = warps::warp_zigzag(src, amp, wl, true, false, phase);
    finish(src, out, st)
}

/// Mode `zigzag` — labelled "Ripple" in the catalogue: concentric rings.
pub fn ripple_rings(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let cx = st.f32("centerX") / 100.0 * ctx.w as f32;
    let cy = st.f32("centerY") / 100.0 * ctx.h as f32;
    let r = radius_px(st, ctx).max(2.0);
    let ridges = st.f32("ridges").max(1.0);
    let amp = (st.f32("amount").abs() / 100.0) * 24.0 * ctx.scale();
    let phase = ctx.t() * ctx.phase(st.f32("animSpeed")) * 3.0;
    let out = warps::warp_ripple(src, cx, cy, r, ridges, amp, phase);
    finish(src, out, st)
}

pub fn polar(src: &Bitmap, st: &State, _ctx: &RCtx) -> Bitmap {
    let amt = (st.f32("amount").abs() / 100.0).clamp(0.0, 1.0);
    let rot = st.f32("rotation");
    let out = warps::warp_polar(src, amt, rot, true);
    finish(src, out, st)
}

pub fn shear(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let amt = (st.f32("amount") / 100.0) * 80.0 * ctx.scale();
    let period = (st.f32("period") * ctx.scale()).max(2.0);
    let angle = st.f32("angle");
    let phase = ctx.t() * ctx.phase(st.f32("animSpeed")) * 2.0;
    let out = warps::warp_shear(src, amt, period, angle, phase);
    finish(src, out, st)
}

pub fn motion_blur(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let len = st.f32("blurRadius") * ctx.scale() * 2.0;
    let out = blurs::motion_blur(src, len, st.f32("blurAngle"));
    finish(src, out, st)
}

pub fn tilt_shift(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let r = st.f32("blurRadius") * ctx.scale() * 1.5;
    let out = blurs::tilt_shift(
        src,
        r,
        st.f32("focusY"),
        st.f32("focusWidth"),
        st.f32("focusFalloff"),
    );
    finish(src, out, st)
}

pub fn gaussian_blur(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let sigma = st.f32("blurRadius") * 0.5 * ctx.scale();
    let out = if sigma > 0.05 {
        blurs::gaussian_blur(src, sigma)
    } else {
        src.clone()
    };
    finish(src, out, st)
}

pub fn radial_blur(src: &Bitmap, st: &State, ctx: &RCtx) -> Bitmap {
    let amt = st.f32("blurRadius") * ctx.scale() * 2.0;
    let cx = st.f32("centerX") / 100.0 * ctx.w as f32;
    let cy = st.f32("centerY") / 100.0 * ctx.h as f32;
    let out = blurs::radial_blur(src, amt, cx, cy, true);
    finish(src, out, st)
}
