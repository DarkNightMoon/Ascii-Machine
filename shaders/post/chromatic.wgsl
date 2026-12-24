// Chromatic aberration: radial RGB split growing with distance from centre.
// p0 = (offset_px, 0, 0, 0), p1 = (center_x, center_y, falloff, 0)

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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let center = u.p1.xy;
    let d = in.uv - center;
    let r = length(d);
    let k = u.p0.x * (0.35 + u.p1.z * r * r) / u.res.x;
    let rr = textureSample(src_tex, src_samp, in.uv + d * k * 2.0).r;
    let gg = textureSample(src_tex, src_samp, in.uv).g;
    let bb = textureSample(src_tex, src_samp, in.uv - d * k * 2.0).b;
    return vec4<f32>(rr, gg, bb, 1.0);
}
