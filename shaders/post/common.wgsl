// Shared helpers for GLYPH post-processing shaders. Every post shader binds:
//   @group(0) @binding(0) source texture
//   @group(0) @binding(1) linear sampler
//   @group(0) @binding(2) Params uniform
// and exposes vs_main / fs_main.

struct Params {
    // resolution.xy, frame, time
    res: vec4<f32>,
    // amount, radius, angle, scale
    p0: vec4<f32>,
    // color.rgb, strength
    p1: vec4<f32>,
    // color2.rgb, threshold
    p2: vec4<f32>,
    // extra parameters (mode specific)
    p3: vec4<f32>,
}

const PI: f32 = 3.141592653589793;

fn fullscreen_uv(pos: vec4<f32>) -> vec2<f32> {
    // NDC (-1..1) to 0..1 with the origin at the top-left.
    return vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn bayer4(xy: vec2<i32>) -> f32 {
    let x = xy.x & 3;
    let y = xy.y & 3;
    var idx = 0u;
    if (x == 0) { idx = 0u; } else if (x == 1) { idx = 8u; } else if (x == 2) { idx = 2u; } else { idx = 10u; }
    if (y == 1) { idx = idx + 12u; } else if (y == 2) { idx = idx + 3u; } else if (y == 3) { idx = idx + 15u; }
    // Reorder to the canonical 4x4 Bayer matrix.
    let matrix = array<f32, 16>(
        0.0, 8.0, 2.0, 10.0,
        12.0, 4.0, 14.0, 6.0,
        3.0, 11.0, 1.0, 9.0,
        15.0, 7.0, 13.0, 5.0
    );
    return (matrix[idx] + 0.5) / 16.0;
}
