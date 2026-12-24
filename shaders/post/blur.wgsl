// Separable Gaussian blur. p0 = (radius_px, direction_x, direction_y, 0).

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
    let radius = clamp(u.p0.x, 0.0, 64.0);
    let dir = u.p0.yz / u.res.xy * radius;
    let sigma = max(radius * 0.5, 0.5);
    var acc = vec4<f32>(0.0);
    var wsum = 0.0;
    let steps = i32(min(ceil(radius), 32.0));
    for (var i = -steps; i <= steps; i = i + 1) {
        let fi = f32(i);
        let w = exp(-0.5 * fi * fi / (sigma * sigma));
        acc = acc + textureSample(src_tex, src_samp, in.uv + dir * fi / max(radius, 1.0)) * w;
        wsum = wsum + w;
    }
    return acc / max(wsum, 1e-5);
}
