// Final grade: Levels (in/out black & white, gamma), then HSL saturation and
// hue shift. Mirrors `glyph_effects::grade::apply_grade` (curves stay on CPU).
//   p0 = (in_black, in_white, gamma, saturation multiplier)
//   p1 = (hue_shift_degrees, out_black, out_white, 0)
// All level values are normalised to 0..1.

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

fn rgb_to_hsl(c: vec3<f32>) -> vec3<f32> {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let l = (mx + mn) * 0.5;
    let d = mx - mn;
    var s = 0.0;
    if d != 0.0 {
        s = d / (1.0 - abs(2.0 * l - 1.0));
    }
    var h = 0.0;
    if d != 0.0 {
        if mx == c.r {
            h = 60.0 * (((c.g - c.b) / d) % 6.0);
        } else if mx == c.g {
            h = 60.0 * ((c.b - c.r) / d + 2.0);
        } else {
            h = 60.0 * ((c.r - c.g) / d + 4.0);
        }
    }
    if h < 0.0 {
        h = h + 360.0;
    }
    return vec3<f32>(h, s, l);
}

fn hue_to_rgb(p: f32, q: f32, t_in: f32) -> f32 {
    var t = t_in;
    if t < 0.0 {
        t = t + 1.0;
    }
    if t > 1.0 {
        t = t - 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    return p;
}

fn hsl_to_rgb(h_in: f32, s: f32, l: f32) -> vec3<f32> {
    let h = (((h_in % 360.0) + 360.0) % 360.0) / 360.0;
    if s <= 0.0 {
        return vec3<f32>(l);
    }
    var q = l + s - l * s;
    if l < 0.5 {
        q = l * (1.0 + s);
    }
    let p = 2.0 * l - q;
    return vec3<f32>(
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    );
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var c = textureSample(src_tex, src_samp, in.uv);
    let range = max(u.p0.y - u.p0.x, 1e-4);
    var v = clamp((c.rgb - vec3<f32>(u.p0.x)) / range, vec3<f32>(0.0), vec3<f32>(1.0));
    v = pow(v, vec3<f32>(1.0 / max(u.p0.z, 0.05)));
    v = u.p1.y + v * (u.p1.z - u.p1.y);
    if abs(u.p0.w - 1.0) > 1e-3 || abs(u.p1.x) > 1e-3 {
        let hsl = rgb_to_hsl(v);
        let h = (hsl.x + u.p1.x) % 360.0;
        let s = clamp(hsl.y * u.p0.w, 0.0, 1.0);
        v = hsl_to_rgb(h, s, hsl.z);
    }
    return vec4<f32>(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
}
