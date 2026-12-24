//! Graph execution with per-node caching and invalidation.

use crate::catalog::{self, SocketType};
use crate::graph::{Graph, Node};
use glyph_core::{clamp_u8, codes, Bitmap, GlyphError, GlyphResult, RenderMode, State};
use glyph_effects::grade::{apply_grade, Grade};
use glyph_effects::{FxContext, PostFx};
use glyph_render::pipeline::{self, PipelineInput};
use glyph_render::RenderOptions;
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum Value {
    Image(Arc<Bitmap>),
    Video(Arc<Bitmap>),
    Number(f32),
    Text(String),
    Bool(bool),
    Color([u8; 4]),
    Mask(Arc<Vec<u8>>),
    Style(Arc<State>),
    Effect(Arc<PostFx>),
    None,
}

impl Value {
    pub fn ty(&self) -> SocketType {
        match self {
            Value::Image(_) => SocketType::Image,
            Value::Video(_) => SocketType::Video,
            Value::Number(_) => SocketType::Number,
            Value::Text(_) => SocketType::Text,
            Value::Bool(_) => SocketType::Bool,
            Value::Color(_) => SocketType::Color,
            Value::Mask(_) => SocketType::Mask,
            Value::Style(_) => SocketType::Style,
            Value::Effect(_) => SocketType::Effect,
            Value::None => SocketType::Any,
        }
    }
}

/// A generative job requested by a `generative.generate` node.
#[derive(Clone, Debug)]
pub struct GenJob {
    pub preset_id: String,
    pub prompt: String,
    pub negative: String,
    pub strength: f32,
    pub aspect: String,
    pub resolution: String,
    pub has_source: bool,
    pub source: Option<Bitmap>,
}

type Generator<'a> = &'a dyn Fn(&GenJob) -> GlyphResult<Bitmap>;

/// External inputs for an execution run.
pub struct RunContext<'a> {
    pub images: HashMap<String, Bitmap>,
    pub allow_pro: bool,
    pub generate: Option<Generator<'a>>,
}

impl<'a> RunContext<'a> {
    pub fn new() -> Self {
        Self {
            images: HashMap::new(),
            allow_pro: true,
            generate: None,
        }
    }
    pub fn with_image(mut self, key: &str, img: Bitmap) -> Self {
        self.images.insert(key.to_string(), img);
        self
    }
}

impl Default for RunContext<'_> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct NodeError {
    pub node: String,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct RunResult {
    pub outputs: HashMap<String, BTreeMap<String, Value>>,
    pub order: Vec<String>,
    /// Node ids evaluated in this run (cache misses).
    pub evaluated: Vec<String>,
    /// Node ids served from cache.
    pub cached: Vec<String>,
}

impl RunResult {
    pub fn output(&self, node: &str, socket: &str) -> Option<&Value> {
        self.outputs.get(node).and_then(|m| m.get(socket))
    }
    /// The image of the first output node, if any.
    pub fn final_image(&self, graph: &Graph) -> Option<Arc<Bitmap>> {
        for n in graph.nodes.iter().filter(|n| n.kind.starts_with("output.")) {
            if let Some(Value::Image(img)) = self.output(&n.id, "image") {
                return Some(img.clone());
            }
        }
        None
    }
}

#[derive(Clone, Debug)]
struct CacheEntry {
    key: u64,
    outputs: BTreeMap<String, Value>,
}

#[derive(Default)]
pub struct Engine {
    cache: HashMap<String, CacheEntry>,
}

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget cached results for a node and everything downstream of it.
    pub fn invalidate(&mut self, graph: &Graph, node_id: &str) {
        for id in graph.descendants(node_id) {
            self.cache.remove(&id);
        }
    }

    pub fn invalidate_all(&mut self) {
        self.cache.clear();
    }

    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    pub fn is_cached(&self, node_id: &str) -> bool {
        self.cache.contains_key(node_id)
    }

    fn node_key(_graph: &Graph, node: &Node, upstream: &[(String, u64)]) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        h = fnv(h, node.kind.as_bytes());
        h = fnv(h, &[node.bypass as u8]);
        let params = serde_json::to_vec(&node.params).unwrap_or_default();
        h = fnv(h, &params);
        for (socket, k) in upstream {
            h = fnv(h, socket.as_bytes());
            h = fnv(h, &k.to_le_bytes());
        }
        h
    }

    /// Run the graph and return every node's outputs.
    pub fn run(&mut self, graph: &Graph, ctx: &RunContext<'_>) -> GlyphResult<RunResult> {
        graph
            .validate()
            .map_err(|e| GlyphError::new(codes::FLOW_INVALID_GRAPH, e.message))?;
        let order = graph.topo_order()?;
        let mut keys: HashMap<String, u64> = HashMap::new();
        let mut outputs: HashMap<String, BTreeMap<String, Value>> = HashMap::new();
        let mut evaluated = Vec::new();
        let mut cached = Vec::new();
        for id in &order {
            let node = graph
                .node(id)
                .ok_or_else(|| GlyphError::new(codes::FLOW_INVALID_GRAPH, "missing node"))?;
            let mut upstream = Vec::new();
            let mut inputs: BTreeMap<String, Value> = BTreeMap::new();
            for e in graph.edges.iter().filter(|e| &e.to.node == id) {
                let k = keys.get(&e.from.node).copied().unwrap_or(0);
                upstream.push((e.to.socket.clone(), k));
                if let Some(v) = outputs
                    .get(&e.from.node)
                    .and_then(|m| m.get(&e.from.socket))
                {
                    inputs.insert(e.to.socket.clone(), v.clone());
                }
            }
            upstream.sort();
            // Input image identity is part of the key so swapping a source
            // re-renders its descendants.
            if node.kind.starts_with("input.") {
                for (k, img) in &ctx.images {
                    let mut h = fnv(0, k.as_bytes());
                    h = fnv(h, &img.width.to_le_bytes());
                    h = fnv(h, &img.height.to_le_bytes());
                    h = fnv(h, &img.data);
                    upstream.push((format!("$src:{k}"), h));
                }
                upstream.push(("$pro".into(), ctx.allow_pro as u64));
            }
            let key = Self::node_key(graph, node, &upstream);
            keys.insert(id.clone(), key);
            if let Some(entry) = self.cache.get(id) {
                if entry.key == key {
                    outputs.insert(id.clone(), entry.outputs.clone());
                    cached.push(id.clone());
                    continue;
                }
            }
            let vals = eval_node(node, &inputs, ctx).map_err(|e| {
                GlyphError::new(
                    e.code.as_str(),
                    format!("node '{}' ({}): {}", node.id, node.title, e.message),
                )
            })?;
            let spec = catalog::spec(&node.kind)
                .ok_or_else(|| GlyphError::new(codes::FLOW_UNKNOWN_NODE, "unknown node"))?;
            let mut map = BTreeMap::new();
            for (i, out) in spec.outputs.iter().enumerate() {
                let v = if node.bypass {
                    inputs.values().next().cloned().unwrap_or(Value::None)
                } else {
                    vals.get(i).cloned().unwrap_or(Value::None)
                };
                map.insert(out.name.to_string(), v);
            }
            self.cache.insert(
                id.clone(),
                CacheEntry {
                    key,
                    outputs: map.clone(),
                },
            );
            outputs.insert(id.clone(), map);
            evaluated.push(id.clone());
        }
        Ok(RunResult {
            outputs,
            order,
            evaluated,
            cached,
        })
    }

    /// Live preview: run everything and return the first output image.
    pub fn preview(&mut self, graph: &Graph, ctx: &RunContext<'_>) -> GlyphResult<Arc<Bitmap>> {
        let res = self.run(graph, ctx)?;
        res.final_image(graph).ok_or_else(|| {
            GlyphError::new(
                codes::FLOW_INVALID_GRAPH,
                "graph has no output node with an image",
            )
        })
    }
}

fn node_error(code: &str, msg: impl Into<String>) -> GlyphError {
    GlyphError::new(code, msg.into())
}

fn parse_hex(s: &str) -> GlyphResult<[u8; 4]> {
    let h = s.trim().trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    match h.len() {
        6 => Ok([p(0), p(2), p(4), 255]),
        8 => Ok([p(0), p(2), p(4), p(6)]),
        _ => Err(node_error(
            codes::INVALID_PARAMETER,
            format!("invalid colour '{s}'"),
        )),
    }
}

fn p_str<'a>(params: &'a BTreeMap<String, Json>, key: &str) -> &'a str {
    params.get(key).and_then(|v| v.as_str()).unwrap_or("")
}
fn p_f32(params: &BTreeMap<String, Json>, key: &str, def: f32) -> f32 {
    params
        .get(key)
        .and_then(|v| {
            v.as_f64()
                .map(|f| f as f32)
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(def)
}
fn p_i32(params: &BTreeMap<String, Json>, key: &str, def: i32) -> i32 {
    p_f32(params, key, def as f32) as i32
}
fn p_bool(params: &BTreeMap<String, Json>, key: &str, def: bool) -> bool {
    params.get(key).and_then(|v| v.as_bool()).unwrap_or(def)
}

fn style_from_params(params: &BTreeMap<String, Json>) -> GlyphResult<State> {
    let mode_id = p_str(params, "mode");
    let mode = RenderMode::from_id(mode_id).ok_or_else(|| {
        node_error(
            codes::INVALID_PARAMETER,
            format!("unknown mode '{mode_id}'"),
        )
    })?;
    let delta_json = p_str(params, "params");
    let delta: Json = if delta_json.trim().is_empty() {
        Json::Object(Default::default())
    } else {
        serde_json::from_str(delta_json)
            .map_err(|e| node_error(codes::INVALID_PARAMETER, format!("params JSON: {e}")))?
    };
    let mut map = BTreeMap::new();
    if let Some(o) = delta.as_object() {
        for (k, v) in o {
            let val: glyph_core::Value = serde_json::from_value(v.clone())
                .map_err(|e| node_error(codes::INVALID_PARAMETER, format!("param '{k}': {e}")))?;
            map.insert(k.clone(), val);
        }
    }
    State::reset_then_layer(mode, &map).map_err(|e| node_error(codes::INVALID_PARAMETER, e.message))
}

fn effect_from(
    _params: &BTreeMap<String, Json>,
    key: &str,
    settings_str: &str,
) -> GlyphResult<PostFx> {
    if !glyph_effects::is_effect_key(key) {
        return Err(node_error(
            codes::INVALID_PARAMETER,
            format!("unknown effect '{key}'"),
        ));
    }
    let mut fx = PostFx::new();
    fx.enable(key)
        .map_err(|e| node_error(codes::INVALID_PARAMETER, e.message))?;
    if !settings_str.trim().is_empty() {
        let settings: Json = serde_json::from_str(settings_str)
            .map_err(|e| node_error(codes::INVALID_PARAMETER, format!("settings JSON: {e}")))?;
        if let Some(o) = settings.as_object() {
            for (pk, pv) in o {
                let val: glyph_core::Value = serde_json::from_value(pv.clone())
                    .map_err(|e| node_error(codes::INVALID_PARAMETER, e.to_string()))?;
                fx.set_param(key, pk, val)
                    .map_err(|e| node_error(codes::INVALID_PARAMETER, e.message))?;
            }
        }
    }
    Ok(fx)
}

fn resize(src: &Bitmap, w: u32, h: u32, bilinear: bool) -> GlyphResult<Bitmap> {
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return Err(node_error(
            codes::INVALID_PARAMETER,
            "target size must be 1-16384",
        ));
    }
    let mut out = Bitmap::new(w, h, [0, 0, 0, 0]);
    let (sw, sh) = (src.width.max(1) as f32, src.height.max(1) as f32);
    for y in 0..h {
        for x in 0..w {
            let fx = (x as f32 + 0.5) / w as f32 * sw - 0.5;
            let fy = (y as f32 + 0.5) / h as f32 * sh - 0.5;
            let c = if bilinear {
                let x0 = fx.floor() as i32;
                let y0 = fy.floor() as i32;
                let tx = fx - fx.floor();
                let ty = fy - fy.floor();
                let g = |ix: i32, iy: i32| -> [f32; 4] {
                    let p = src.get_clamped(ix, iy);
                    [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
                };
                let (a, b, cc, d) = (g(x0, y0), g(x0 + 1, y0), g(x0, y0 + 1), g(x0 + 1, y0 + 1));
                let mut px = [0u8; 4];
                for i in 0..4 {
                    let top = a[i] * (1.0 - tx) + b[i] * tx;
                    let bot = cc[i] * (1.0 - tx) + d[i] * tx;
                    px[i] = clamp_u8(top * (1.0 - ty) + bot * ty);
                }
                px
            } else {
                src.get_clamped(fx.round() as i32, fy.round() as i32)
            };
            out.set(x as i32, y as i32, c);
        }
    }
    Ok(out)
}

fn crop(src: &Bitmap, x: f32, y: f32, w: f32, h: f32) -> GlyphResult<Bitmap> {
    if x < 0.0 || y < 0.0 || w <= 0.0 || h <= 0.0 || x + w > 1.001 || y + h > 1.001 {
        return Err(node_error(
            codes::INVALID_PARAMETER,
            "crop rectangle must lie inside the image",
        ));
    }
    let x0 = (x * src.width as f32).round() as u32;
    let y0 = (y * src.height as f32).round() as u32;
    let x1 = (((x + w) * src.width as f32).round() as u32)
        .min(src.width)
        .max(x0 + 1)
        .min(src.width);
    let y1 = (((y + h) * src.height as f32).round() as u32)
        .min(src.height)
        .max(y0 + 1)
        .min(src.height);
    let mut out = Bitmap::new(x1 - x0, y1 - y0, [0, 0, 0, 0]);
    for yy in y0..y1 {
        for xx in x0..x1 {
            out.set((xx - x0) as i32, (yy - y0) as i32, src.get_u(xx, yy));
        }
    }
    Ok(out)
}

fn rotate(src: &Bitmap, deg: i32) -> Bitmap {
    let (w, h) = (src.width, src.height);
    let (nw, nh) = if deg % 180 == 0 { (w, h) } else { (h, w) };
    let mut out = Bitmap::new(nw, nh, [0, 0, 0, 0]);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = match deg.rem_euclid(360) {
                90 => (h - 1 - y, x),
                180 => (w - 1 - x, h - 1 - y),
                270 => (y, w - 1 - x),
                _ => (x, y),
            };
            out.set(dx as i32, dy as i32, src.get_u(x, y));
        }
    }
    out
}

fn move_scale(src: &Bitmap, ox: i32, oy: i32, scale: f32, bg: [u8; 4]) -> GlyphResult<Bitmap> {
    if !(scale.is_finite() && scale > 0.0 && scale <= 8.0) {
        return Err(node_error(
            codes::INVALID_PARAMETER,
            "scale must be in (0, 8]",
        ));
    }
    let w = ((src.width as f32 * scale).round() as u32).max(1);
    let h = ((src.height as f32 * scale).round() as u32).max(1);
    let scaled = resize(src, w, h, true)?;
    let mut out = Bitmap::new(w + 2 * ox.unsigned_abs(), h + 2 * oy.unsigned_abs(), bg);
    let dx = if ox < 0 { 0 } else { ox as u32 };
    let dy = if oy < 0 { 0 } else { oy as u32 };
    for y in 0..h {
        for x in 0..w {
            let tx = dx + x;
            let ty = dy + y;
            if tx < out.width && ty < out.height {
                out.set(tx as i32, ty as i32, scaled.get_u(x, y));
            }
        }
    }
    Ok(out)
}

fn blend(base: &Bitmap, over: &Bitmap, mode: &str, opacity: f32) -> Bitmap {
    let mut out = base.clone();
    let op = opacity.clamp(0.0, 1.0);
    for y in 0..out.height {
        for x in 0..out.width {
            let b = out.get_u(x, y);
            let o = over.get_clamped(x as i32, y as i32);
            let (ba, oa) = (b[3] as f32 / 255.0, (o[3] as f32 / 255.0) * op);
            if oa <= 0.0 {
                continue;
            }
            let mut px = [0u8; 4];
            for i in 0..3 {
                let bf = b[i] as f32 / 255.0;
                let of = o[i] as f32 / 255.0;
                let m = match mode {
                    "multiply" => bf * of,
                    "screen" => 1.0 - (1.0 - bf) * (1.0 - of),
                    "overlay" => {
                        if bf < 0.5 {
                            2.0 * bf * of
                        } else {
                            1.0 - 2.0 * (1.0 - bf) * (1.0 - of)
                        }
                    }
                    "darken" => bf.min(of),
                    "lighten" => bf.max(of),
                    "difference" => (bf - of).abs(),
                    "add" => (bf + of).min(1.0),
                    _ => of,
                };
                px[i] = clamp_u8((bf * (1.0 - oa) + m * oa) * 255.0);
            }
            px[3] = clamp_u8(((ba * (1.0 - oa) + oa).clamp(0.0, 1.0)) * 255.0);
            out.set(x as i32, y as i32, px);
        }
    }
    out
}

fn composite_with_mask(
    base: &Bitmap,
    over: &Bitmap,
    mask: Option<&Vec<u8>>,
    opacity: f32,
) -> Bitmap {
    let mut out = base.clone();
    let op = opacity.clamp(0.0, 1.0);
    for y in 0..out.height {
        for x in 0..out.width {
            let b = out.get_u(x, y);
            let o = over.get_clamped(x as i32, y as i32);
            let mut k = o[3] as f32 / 255.0 * op;
            if let Some(m) = mask {
                let mi = (y as usize) * over.width as usize
                    + x.min(over.width.saturating_sub(1)) as usize;
                k *= m.get(mi).copied().unwrap_or(255) as f32 / 255.0;
            }
            let mut px = [0u8; 4];
            for i in 0..4 {
                px[i] = clamp_u8(b[i] as f32 * (1.0 - k) + o[i] as f32 * k);
            }
            out.set(x as i32, y as i32, px);
        }
    }
    out
}

fn eval_node(
    node: &Node,
    inputs: &BTreeMap<String, Value>,
    ctx: &RunContext<'_>,
) -> GlyphResult<Vec<Value>> {
    let p = &node.params;
    let image_in = |name: &str| -> GlyphResult<Bitmap> {
        match inputs.get(name) {
            Some(Value::Image(i)) | Some(Value::Video(i)) => Ok((**i).clone()),
            Some(Value::None) | None => Err(node_error(
                codes::FLOW_INVALID_GRAPH,
                format!("input '{name}' is not connected"),
            )),
            Some(other) => Err(node_error(
                codes::FLOW_PORT_TYPE_MISMATCH,
                format!("input '{name}' is {}, expected Image", other.ty().label()),
            )),
        }
    };
    let out_single = |v: Value| Ok(vec![v]);
    match node.kind.as_str() {
        "input.image" => {
            let key = p_str(p, "source");
            let img = ctx
                .images
                .get(key)
                .or_else(|| ctx.images.values().next())
                .ok_or_else(|| {
                    node_error(
                        codes::MEDIA_DECODE_FAILED,
                        format!("no source image '{key}'"),
                    )
                })?;
            out_single(Value::Image(Arc::new(img.clone())))
        }
        "input.video" => {
            let key = p_str(p, "source");
            let img = ctx
                .images
                .get(key)
                .or_else(|| ctx.images.values().next())
                .ok_or_else(|| {
                    node_error(codes::MEDIA_DECODE_FAILED, "no video frame available")
                })?;
            Ok(vec![
                Value::Video(Arc::new(img.clone())),
                Value::Image(Arc::new(img.clone())),
            ])
        }
        "input.number" => out_single(Value::Number(p_f32(p, "value", 0.5))),
        "input.text" => out_single(Value::Text(p_str(p, "text").to_string())),
        "input.color" => out_single(Value::Color(parse_hex(p_str(p, "color"))?)),
        "transform.move" => {
            let img = image_in("image")?;
            let bg = parse_hex(p_str(p, "background"))?;
            out_single(Value::Image(Arc::new(move_scale(
                &img,
                p_i32(p, "offsetX", 0),
                p_i32(p, "offsetY", 0),
                p_f32(p, "scale", 1.0),
                bg,
            )?)))
        }
        "transform.crop" => {
            let img = image_in("image")?;
            out_single(Value::Image(Arc::new(crop(
                &img,
                p_f32(p, "x", 0.0),
                p_f32(p, "y", 0.0),
                p_f32(p, "w", 1.0),
                p_f32(p, "h", 1.0),
            )?)))
        }
        "transform.rotate" => {
            let img = image_in("image")?;
            let a = p_i32(p, "angle", 90);
            if ![0, 90, 180, 270].contains(&a) {
                return Err(node_error(
                    codes::INVALID_PARAMETER,
                    "angle must be 0, 90, 180 or 270",
                ));
            }
            out_single(Value::Image(Arc::new(rotate(&img, a))))
        }
        "transform.resize" => {
            let img = image_in("image")?;
            let w = p_i32(p, "width", 512).max(1) as u32;
            let h = p_i32(p, "height", 512).max(1) as u32;
            out_single(Value::Image(Arc::new(resize(
                &img,
                w,
                h,
                p_str(p, "filter") == "bilinear",
            )?)))
        }
        "style.renderer" | "style.generic" => {
            out_single(Value::Style(Arc::new(style_from_params(p)?)))
        }
        "style.effect" => {
            let fx = effect_from(p, p_str(p, "effect"), p_str(p, "settings"))?;
            out_single(Value::Effect(Arc::new(fx)))
        }
        "render.style" | "render.character" | "render.pixel" | "render.dither"
        | "render.geometric" | "render.procedural" => {
            let img = image_in("image")?;
            let state = match inputs.get("style") {
                Some(Value::Style(s)) => (**s).clone(),
                None => {
                    let fallback = match node.kind.as_str() {
                        "render.character" => "characters",
                        "render.pixel" => "pixel",
                        "render.dither" => "dither",
                        "render.geometric" => "lines",
                        "render.procedural" => "flowfield",
                        _ => "dither",
                    };
                    State::with_mode(RenderMode::from_id(fallback).unwrap())
                }
                Some(other) => {
                    return Err(node_error(
                        codes::FLOW_PORT_TYPE_MISMATCH,
                        format!("style input is {}", other.ty().label()),
                    ))
                }
            };
            let opts = RenderOptions {
                frame: p_i32(p, "frame", 0).max(0) as u64,
                time: 0.0,
                animate: p_bool(p, "animate", false),
                allow_pro: ctx.allow_pro,
            };
            let out = pipeline::render(
                &img,
                &PipelineInput::new(&state, &PostFx::new(), &Grade::default()).with_options(opts),
            )?;
            out_single(Value::Image(Arc::new(out)))
        }
        "effect.apply" => {
            let img = image_in("image")?;
            let fx = match inputs.get("effect") {
                Some(Value::Effect(f)) => (**f).clone(),
                _ => effect_from(p, p_str(p, "effect"), p_str(p, "settings"))?,
            };
            let mut out = img;
            let fxc = FxContext::new(out.width, out.height, 0, 0.0);
            glyph_effects::apply_post_fx(&mut out, &fx, &fxc, ctx.allow_pro)?;
            out_single(Value::Image(Arc::new(out)))
        }
        "grade.colour" => {
            let img = image_in("image")?;
            let gj = p_str(p, "grade");
            let grade = if gj.trim().is_empty() {
                Grade::default()
            } else {
                Grade::from_json(&serde_json::from_str(gj).map_err(|e| {
                    node_error(codes::INVALID_PARAMETER, format!("grade JSON: {e}"))
                })?)
                .map_err(|e| node_error(codes::INVALID_PARAMETER, e))?
            };
            let mut out = img;
            apply_grade(&mut out, &grade);
            out_single(Value::Image(Arc::new(out)))
        }
        "composite.blend" => {
            let base = image_in("base")?;
            let over = image_in("overlay")?;
            out_single(Value::Image(Arc::new(blend(
                &base,
                &over,
                p_str(p, "mode"),
                p_f32(p, "opacity", 1.0),
            ))))
        }
        "composite.composite" => {
            let base = image_in("base")?;
            let over = image_in("overlay")?;
            let mask = match inputs.get("mask") {
                Some(Value::Mask(m)) => Some((**m).clone()),
                _ => None,
            };
            out_single(Value::Image(Arc::new(composite_with_mask(
                &base,
                &over,
                mask.as_ref(),
                p_f32(p, "opacity", 1.0),
            ))))
        }
        "composite.mask" => {
            let img = image_in("image")?;
            let ch = p_str(p, "channel");
            let inv = p_bool(p, "invert", false);
            let mut mask = Vec::with_capacity((img.width * img.height) as usize);
            let mut gray = Bitmap::new(img.width, img.height, [0, 0, 0, 255]);
            for y in 0..img.height {
                for x in 0..img.width {
                    let px = img.get_u(x, y);
                    let mut v = match ch {
                        "alpha" => px[3],
                        "red" => px[0],
                        "green" => px[1],
                        "blue" => px[2],
                        _ => clamp_u8(
                            0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32,
                        ),
                    };
                    if inv {
                        v = 255 - v;
                    }
                    mask.push(v);
                    gray.set(x as i32, y as i32, [v, v, v, 255]);
                }
            }
            Ok(vec![
                Value::Mask(Arc::new(mask)),
                Value::Image(Arc::new(gray)),
            ])
        }
        "generative.generate" => {
            let preset_id = p_str(p, "preset").to_string();
            let preset = glyph_presets::preset_by_id(&preset_id).ok_or_else(|| {
                node_error(
                    codes::UNKNOWN_PARAMETER,
                    format!("unknown generative preset '{preset_id}'"),
                )
            })?;
            let strength = p_f32(p, "strength", preset.default_strength as f32);
            let prompt = preset
                .render_prompt(strength, p_str(p, "direction"))
                .map_err(|e| node_error(codes::INVALID_PARAMETER, e))?;
            let aspect = p_str(p, "aspect").to_string();
            preset
                .validate_aspect(&aspect)
                .map_err(|e| node_error(codes::INVALID_PARAMETER, e))?;
            let resolution = p_str(p, "resolution").to_string();
            preset
                .validate_resolution(&resolution)
                .map_err(|e| node_error(codes::INVALID_PARAMETER, e))?;
            let source = match inputs.get("image") {
                Some(Value::Image(i)) => Some((**i).clone()),
                _ => None,
            };
            let job = GenJob {
                preset_id,
                prompt,
                negative: preset.negative.to_string(),
                strength,
                aspect,
                resolution,
                has_source: source.is_some(),
                source,
            };
            let gen = ctx.generate.ok_or_else(|| {
                node_error(
                    codes::GEN_PROVIDER_UNAVAILABLE,
                    "no generative provider is configured",
                )
            })?;
            out_single(Value::Image(Arc::new(gen(&job)?)))
        }
        "output.image" | "output.video" | "output.export" => {
            let img = image_in("image")?;
            out_single(Value::Image(Arc::new(img)))
        }
        other => Err(node_error(
            codes::FLOW_UNKNOWN_NODE,
            format!("node kind '{other}' has no implementation"),
        )),
    }
}

/// Compute the parameter summary shown in the inspector for an effect node.
pub fn effect_node_params(key: &str) -> Vec<(&'static str, &'static str, String)> {
    glyph_effects::effect_spec(key)
        .map(|s| {
            s.params
                .iter()
                .map(|p| (p.key, p.label, format!("{:?}", p.default)))
                .collect()
        })
        .unwrap_or_default()
}
