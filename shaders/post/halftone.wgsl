// Halftone screen + threshold. p0 = (cell_px, angle_rad, strength, threshold)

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
    let px = in.uv * u.res.xy;
    let cell = max(u.p0.x, 1.0);
    let ang = u.p0.y;
    let rot = vec2<f32>(cos(ang), sin(ang));
    let p = px / cell;
    let ucoord = dot(p, rot);
    let vcoord = dot(p, vec2<f32>(-rot.y, rot.x));
    let f = fract(vec2<f32>(ucoord, vcoord)) - 0.5;
    let dist = length(f) * 2.0;
    let c = textureSample(src_tex, src_samp, in.uv);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let rad = sqrt(clamp(l, 0.0, 1.0));
    let edge = 1.0 - smoothstep(rad - 0.08, rad + 0.08, dist);
    let ink = vec3<f32>(u.p1.rgb);
    let paper = vec3<f32>(u.p2.rgb);
    let out_c = mix(paper, ink, edge);
    let thr = select(0.0, step(u.p0.w, l), u.p0.w > 0.0);
    return vec4<f32>(mix(c.rgb, out_c, u.p0.z) * (1.0 - thr) + thr * vec3<f32>(step(u.p0.w, l)), 1.0);
}
