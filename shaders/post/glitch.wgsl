// Horizontal slice glitch + RGB shift.
// p0 = (slice_count, shift_amount 0..1, rgb_shift_px, block_size)
// p1 = (seed, 0, 0, 0)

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
    let slices = max(floor(u.p0.x), 1.0);
    let row = floor(in.uv.y * slices);
    let rnd = hash12(vec2<f32>(row, u.p1.x + u.res.z * 0.137));
    let on = step(0.55, rnd);
    let dx = (hash12(vec2<f32>(row, 3.0 + u.p1.x)) - 0.5) * 2.0 * u.p0.y * 0.35 * on;
    let uv = vec2<f32>(fract(in.uv.x + dx), in.uv.y);
    let rgb = u.p0.z / u.res.x;
    let r = textureSample(src_tex, src_samp, uv + vec2<f32>(rgb, 0.0)).r;
    let g = textureSample(src_tex, src_samp, uv).g;
    let b = textureSample(src_tex, src_samp, uv - vec2<f32>(rgb, 0.0)).b;
    return vec4<f32>(r, g, b, 1.0);
}
