//! Node catalogue: typed sockets and parameter schemas for every node kind.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SocketType {
    Image,
    Video,
    Number,
    Text,
    Bool,
    Color,
    Mask,
    Style,
    Effect,
    Any,
}

impl SocketType {
    pub fn accepts(self, from: SocketType) -> bool {
        if self == SocketType::Any || from == SocketType::Any {
            return true;
        }
        if self == from {
            return true;
        }
        // A Video socket accepts a still (first frame) from an Image output.
        matches!((self, from), (SocketType::Video, SocketType::Image))
    }
    pub fn label(self) -> &'static str {
        match self {
            SocketType::Image => "Image",
            SocketType::Video => "Video",
            SocketType::Number => "Number",
            SocketType::Text => "Text",
            SocketType::Bool => "Bool",
            SocketType::Color => "Color",
            SocketType::Mask => "Mask",
            SocketType::Style => "Style",
            SocketType::Effect => "Effect",
            SocketType::Any => "Any",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SocketSpec {
    pub name: &'static str,
    pub ty: SocketType,
    pub optional: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: ParamKind,
    pub default: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Float,
    Int,
    Bool,
    Text,
    Choice(&'static [&'static str]),
    Color,
    Mode,
    Effect,
    EffectParam,
}

#[derive(Clone, Copy, Debug)]
pub struct NodeSpec {
    pub kind: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub inputs: &'static [SocketSpec],
    pub outputs: &'static [SocketSpec],
    pub params: &'static [ParamSpec],
}

const fn input(name: &'static str, ty: SocketType) -> SocketSpec {
    SocketSpec {
        name,
        ty,
        optional: false,
    }
}
const fn opt_input(name: &'static str, ty: SocketType) -> SocketSpec {
    SocketSpec {
        name,
        ty,
        optional: true,
    }
}
const fn output(name: &'static str, ty: SocketType) -> SocketSpec {
    SocketSpec {
        name,
        ty,
        optional: false,
    }
}
const fn param(
    key: &'static str,
    label: &'static str,
    kind: ParamKind,
    default: &'static str,
) -> ParamSpec {
    ParamSpec {
        key,
        label,
        kind,
        default,
    }
}

const FN_NAMES_RENDER: &[&str] = &[
    "style",
    "character",
    "pixel",
    "dither",
    "geometric",
    "procedural",
];
const BLEND_MODES: &[&str] = &[
    "normal",
    "multiply",
    "screen",
    "overlay",
    "darken",
    "lighten",
    "difference",
    "add",
];
const RESOLUTIONS: &[&str] = &["1K", "2K", "4K"];
const ASPECTS: &[&str] = &["1:1", "4:5", "3:4", "2:3", "3:2", "16:9", "9:16"];

static IN_IMAGE: &[SocketSpec] = &[input("image", SocketType::Image)];
static IN_STYLE: &[SocketSpec] = &[
    input("image", SocketType::Image),
    opt_input("style", SocketType::Style),
];
static OUT_IMAGE: &[SocketSpec] = &[output("image", SocketType::Image)];
static OUT_STYLE: &[SocketSpec] = &[output("style", SocketType::Style)];
static OUT_EFFECT: &[SocketSpec] = &[output("effect", SocketType::Effect)];
static IN_EFFECT: &[SocketSpec] = &[
    input("image", SocketType::Image),
    opt_input("effect", SocketType::Effect),
];
static IN_BLEND: &[SocketSpec] = &[
    input("base", SocketType::Image),
    input("overlay", SocketType::Image),
];

pub static CATALOG: &[NodeSpec] = &[
    // Inputs
    NodeSpec {
        kind: "input.image",
        title: "Image",
        category: "Inputs",
        description: "Source still image",
        inputs: &[],
        outputs: OUT_IMAGE,
        params: &[param("source", "Source key", ParamKind::Text, "source")],
    },
    NodeSpec {
        kind: "input.video",
        title: "Video",
        category: "Inputs",
        description: "Source video frame or poster",
        inputs: &[],
        outputs: &[
            output("video", SocketType::Video),
            output("image", SocketType::Image),
        ],
        params: &[
            param("source", "Source key", ParamKind::Text, "video"),
            param("time", "Time (s)", ParamKind::Float, "0"),
        ],
    },
    NodeSpec {
        kind: "input.number",
        title: "Number",
        category: "Inputs",
        description: "Constant number",
        inputs: &[],
        outputs: &[output("value", SocketType::Number)],
        params: &[param("value", "Value", ParamKind::Float, "0.5")],
    },
    NodeSpec {
        kind: "input.text",
        title: "Text",
        category: "Inputs",
        description: "Constant text",
        inputs: &[],
        outputs: &[output("text", SocketType::Text)],
        params: &[param("text", "Text", ParamKind::Text, "")],
    },
    NodeSpec {
        kind: "input.color",
        title: "Color",
        category: "Inputs",
        description: "Constant colour",
        inputs: &[],
        outputs: &[output("color", SocketType::Color)],
        params: &[param("color", "Colour", ParamKind::Color, "#ffffff")],
    },
    // Image manipulation
    NodeSpec {
        kind: "transform.move",
        title: "Transform",
        category: "Image manipulation",
        description: "Move and scale the image on its canvas",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[
            param("offsetX", "Offset X", ParamKind::Int, "0"),
            param("offsetY", "Offset Y", ParamKind::Int, "0"),
            param("scale", "Scale", ParamKind::Float, "1"),
            param("background", "Background", ParamKind::Color, "#000000"),
        ],
    },
    NodeSpec {
        kind: "transform.crop",
        title: "Crop",
        category: "Image manipulation",
        description: "Crop by fractional rectangle",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[
            param("x", "X", ParamKind::Float, "0"),
            param("y", "Y", ParamKind::Float, "0"),
            param("w", "Width", ParamKind::Float, "1"),
            param("h", "Height", ParamKind::Float, "1"),
        ],
    },
    NodeSpec {
        kind: "transform.rotate",
        title: "Rotate",
        category: "Image manipulation",
        description: "Rotate by 90/180/270 degrees",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[param(
            "angle",
            "Angle",
            ParamKind::Choice(&["0", "90", "180", "270"]),
            "90",
        )],
    },
    NodeSpec {
        kind: "transform.resize",
        title: "Resize",
        category: "Image manipulation",
        description: "Resize with nearest or bilinear sampling",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[
            param("width", "Width", ParamKind::Int, "512"),
            param("height", "Height", ParamKind::Int, "512"),
            param(
                "filter",
                "Filter",
                ParamKind::Choice(&["nearest", "bilinear"]),
                "nearest",
            ),
        ],
    },
    // Style builders
    NodeSpec {
        kind: "style.renderer",
        title: "Style Renderer",
        category: "Rendering",
        description: "Any of the 91 render modes with parameter delta",
        inputs: &[],
        outputs: OUT_STYLE,
        params: &[
            param("mode", "Mode", ParamKind::Mode, "dither"),
            param("params", "Parameters (JSON)", ParamKind::Text, "{}"),
        ],
    },
    NodeSpec {
        kind: "style.generic",
        title: "Style Selector",
        category: "Rendering",
        description: "Pick a style from a category family with overrides",
        inputs: &[],
        outputs: OUT_STYLE,
        params: &[
            param("mode", "Mode", ParamKind::Mode, "characters"),
            param("params", "Parameters (JSON)", ParamKind::Text, "{}"),
        ],
    },
    NodeSpec {
        kind: "style.effect",
        title: "Effect",
        category: "Rendering",
        description: "One post effect with parameters",
        inputs: &[],
        outputs: OUT_EFFECT,
        params: &[
            param("effect", "Effect", ParamKind::Effect, "scanLines"),
            param("settings", "Settings (JSON)", ParamKind::Text, "{}"),
        ],
    },
    // Rendering
    NodeSpec {
        kind: "render.style",
        title: "Style Renderer",
        category: "Rendering",
        description: "Render with the connected style",
        inputs: IN_STYLE,
        outputs: OUT_IMAGE,
        params: &[
            param("frame", "Frame", ParamKind::Int, "0"),
            param("animate", "Animate", ParamKind::Bool, "false"),
        ],
    },
    NodeSpec {
        kind: "render.character",
        title: "Character Renderer",
        category: "Rendering",
        description: "ASCII and text modes",
        inputs: IN_STYLE,
        outputs: OUT_IMAGE,
        params: &[param("frames", "Frames", ParamKind::Int, "1")],
    },
    NodeSpec {
        kind: "render.pixel",
        title: "Pixel Renderer",
        category: "Rendering",
        description: "Pixel and block modes",
        inputs: IN_STYLE,
        outputs: OUT_IMAGE,
        params: &[param("scale", "Cell scale", ParamKind::Float, "1")],
    },
    NodeSpec {
        kind: "render.dither",
        title: "Dithering Renderer",
        category: "Rendering",
        description: "Print and dither modes",
        inputs: IN_STYLE,
        outputs: OUT_IMAGE,
        params: &[param("frames", "Frames", ParamKind::Int, "1")],
    },
    NodeSpec {
        kind: "render.geometric",
        title: "Geometric Renderer",
        category: "Rendering",
        description: "Geometric and tiled modes",
        inputs: IN_STYLE,
        outputs: OUT_IMAGE,
        params: &[param("frames", "Frames", ParamKind::Int, "1")],
    },
    NodeSpec {
        kind: "render.procedural",
        title: "Procedural Renderer",
        category: "Rendering",
        description: "Procedural modes (needs a source)",
        inputs: IN_STYLE,
        outputs: OUT_IMAGE,
        params: &[param("frames", "Frames", ParamKind::Int, "1")],
    },
    // Effects
    NodeSpec {
        kind: "effect.apply",
        title: "Apply Effect",
        category: "Effects",
        description: "Apply the connected effect or a chosen one",
        inputs: IN_EFFECT,
        outputs: OUT_IMAGE,
        params: &[
            param("effect", "Effect", ParamKind::Effect, "scanLines"),
            param("settings", "Settings (JSON)", ParamKind::Text, "{}"),
        ],
    },
    NodeSpec {
        kind: "grade.colour",
        title: "Colour Grade",
        category: "Effects",
        description: "Levels, curves and HSL",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[param("grade", "Grade (JSON)", ParamKind::Text, "{}")],
    },
    // Compositing
    NodeSpec {
        kind: "composite.blend",
        title: "Blend",
        category: "Compositing",
        description: "Blend two images",
        inputs: IN_BLEND,
        outputs: OUT_IMAGE,
        params: &[
            param("mode", "Mode", ParamKind::Choice(BLEND_MODES), "normal"),
            param("opacity", "Opacity", ParamKind::Float, "1"),
        ],
    },
    NodeSpec {
        kind: "composite.composite",
        title: "Composite",
        category: "Compositing",
        description: "Composite overlay onto base with optional mask",
        inputs: &[
            opt_input("base", SocketType::Image),
            opt_input("overlay", SocketType::Image),
            opt_input("mask", SocketType::Mask),
        ],
        outputs: OUT_IMAGE,
        params: &[param("opacity", "Opacity", ParamKind::Float, "1")],
    },
    NodeSpec {
        kind: "composite.mask",
        title: "Mask",
        category: "Compositing",
        description: "Luminance or alpha mask from an image",
        inputs: IN_IMAGE,
        outputs: &[
            output("mask", SocketType::Mask),
            output("image", SocketType::Image),
        ],
        params: &[
            param(
                "channel",
                "Channel",
                ParamKind::Choice(&["luma", "alpha", "red", "green", "blue"]),
                "luma",
            ),
            param("invert", "Invert", ParamKind::Bool, "false"),
        ],
    },
    // Generative
    NodeSpec {
        kind: "generative.generate",
        title: "Generative Preset",
        category: "Generative",
        description: "Run a generative preset through the connected provider",
        inputs: &[opt_input("image", SocketType::Image)],
        outputs: OUT_IMAGE,
        params: &[
            param("preset", "Preset", ParamKind::Text, "bit-press"),
            param("strength", "Strength", ParamKind::Float, "65"),
            param("aspect", "Aspect", ParamKind::Choice(ASPECTS), "1:1"),
            param(
                "resolution",
                "Resolution",
                ParamKind::Choice(RESOLUTIONS),
                "1K",
            ),
            param("direction", "Direction", ParamKind::Text, ""),
        ],
    },
    // Output
    NodeSpec {
        kind: "output.image",
        title: "Image Output",
        category: "Output",
        description: "Final image preview and export",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[
            param(
                "scale",
                "Export scale",
                ParamKind::Choice(&["1", "2", "3", "4"]),
                "1",
            ),
            param(
                "format",
                "Format",
                ParamKind::Choice(&["png", "jpeg", "webp", "gif"]),
                "png",
            ),
        ],
    },
    NodeSpec {
        kind: "output.video",
        title: "Video Output",
        category: "Output",
        description: "Animated output over the timeline",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[
            param("duration", "Duration (s)", ParamKind::Float, "2"),
            param("fps", "FPS", ParamKind::Int, "24"),
            param("loop", "Loop", ParamKind::Bool, "true"),
        ],
    },
    NodeSpec {
        kind: "output.export",
        title: "Export Output",
        category: "Output",
        description: "Export target (file written by the export engine)",
        inputs: IN_IMAGE,
        outputs: OUT_IMAGE,
        params: &[
            param("filename", "Filename", ParamKind::Text, "out.png"),
            param("quality", "Quality", ParamKind::Int, "90"),
        ],
    },
];

pub fn spec(kind: &str) -> Option<&'static NodeSpec> {
    CATALOG.iter().find(|s| s.kind == kind)
}

pub fn categories() -> Vec<&'static str> {
    let mut out = Vec::new();
    for s in CATALOG {
        if !out.contains(&s.category) {
            out.push(s.category);
        }
    }
    out
}

pub fn nodes_in_category(cat: &str) -> Vec<&'static NodeSpec> {
    CATALOG.iter().filter(|s| s.category == cat).collect()
}

pub fn default_params(kind: &str) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut m = std::collections::BTreeMap::new();
    if let Some(s) = spec(kind) {
        for p in s.params {
            let v = match p.kind {
                ParamKind::Float => p
                    .default
                    .parse::<f64>()
                    .map(|f| serde_json::json!(f))
                    .unwrap_or(serde_json::Value::Null),
                ParamKind::Int => p
                    .default
                    .parse::<i64>()
                    .map(|i| serde_json::json!(i))
                    .unwrap_or(serde_json::Value::Null),
                ParamKind::Bool => serde_json::json!(p.default == "true"),
                ParamKind::Choice(_) => {
                    // Numeric-looking choices are stored as numbers.
                    if let Ok(i) = p.default.parse::<i64>() {
                        if p.kind == ParamKind::Choice(&["0", "90", "180", "270"])
                            || p.key == "scale"
                        {
                            serde_json::json!(i)
                        } else {
                            serde_json::json!(p.default)
                        }
                    } else {
                        serde_json::json!(p.default)
                    }
                }
                _ => serde_json::json!(p.default),
            };
            m.insert(p.key.to_string(), v);
        }
    }
    m
}

pub fn _unused() -> &'static [&'static str] {
    FN_NAMES_RENDER
}
