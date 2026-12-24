// Vignette + CRT scanlines in one pass.
// p0 = (vignette_amount, vignette_softness, scanline_amount, scanline_density)
// p1 = (flicker, noise_amount, curvature, 0)

struct Params {
    res: vec4<f32>,
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
    p3: vec4<f32>,
}

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;
@group(0) @binding(2) var<uniform> u: Params;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    let xy = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var out: VsOut;
    out.pos = vec4<f32>(xy.x * 2.0 - 1.0, 1.0 - xy.y * 2.0, 0.0, 1.0);
    out.uv = xy;
    return out;
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Barrel curvature.
    let centered = in.uv * 2.0 - 1.0;
    let r2 = dot(centered, centered);
    let warped = centered * (1.0 + u.p1.z * 0.25 * r2);
    let uv = warped * 0.5 + 0.5;
    var c = vec3<f32>(0.0);
    if (uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0) {
        c = textureSample(src_tex, src_samp, uv).rgb;
    }
    // Vignette.
    let vig = 1.0 - u.p0.x * smoothstep(u.p0.y, 1.0 + u.p0.y, r2);
    c = c * clamp(vig, 0.0, 1.0);
    // Scanlines.
    let line = sin(in.uv.y * u.res.y * u.p0.w * 6.2831853) * 0.5 + 0.5;
    c = c * (1.0 - u.p0.z * 0.6 * line);
    // Per-frame flicker and static.
    let flicker = 1.0 - u.p1.x * 0.08 * hash12(vec2<f32>(u.res.z, 7.0));
    c = c * flicker;
    let n = (hash12(in.uv * u.res.xy + u.res.z * 17.0) - 0.5) * u.p1.y;
    return vec4<f32>(clamp(c + vec3<f32>(n), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
