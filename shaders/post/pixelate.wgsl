// Pixelate + ordered-dither quantise. p0 = (block_px, levels, dither_amount, 0)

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

fn bayer4(xy: vec2<i32>) -> f32 {
    let matrix = array<f32, 16>(
        0.0, 8.0, 2.0, 10.0,
        12.0, 4.0, 14.0, 6.0,
        3.0, 11.0, 1.0, 9.0,
        15.0, 7.0, 13.0, 5.0
    );
    let x = xy.x & 3;
    let y = xy.y & 3;
    return (matrix[y * 4 + x] + 0.5) / 16.0;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let px = in.uv * u.res.xy;
    let block = max(floor(u.p0.x), 1.0);
    let cell = floor(px / block);
    let uv = (cell + 0.5) * block / u.res.xy;
    var c = textureSample(src_tex, src_samp, uv).rgb;
    let levels = max(floor(u.p0.y), 2.0);
    let dither = (bayer4(vec2<i32>(cell)) - 0.5) * u.p0.z / levels;
    c = floor(clamp(c + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0)) * (levels - 1.0) + vec3<f32>(0.5)) / (levels - 1.0);
    return vec4<f32>(c, 1.0);
}
