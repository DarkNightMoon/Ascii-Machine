//! Parameter catalogue for the flat engine state.
//!
//! Every key accepted by `State::params` is described here with its control,
//! range and default. The registry is the single source of truth for defaults,
//! clamping, and the panel that renders a mode's controls.

use crate::params::{Control, ParamGroup, ParamSpec, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

use ParamGroup::*;

fn build() -> Vec<ParamSpec> {
    use crate::dither::{DitherAlgo, DitherPalette};
    let mut v: Vec<ParamSpec> = Vec::new();
    macro_rules! slider {
        ($key:literal, $label:literal, $g:ident, $min:expr, $max:expr, $def:expr, $step:expr, $unit:literal) => {
            v.push(ParamSpec::slider(
                $key, $label, $g, $min, $max, $def, $step, $unit,
            ));
        };
    }
    macro_rules! int {
        ($key:literal, $label:literal, $g:ident, $min:expr, $max:expr, $def:expr, $unit:literal) => {
            v.push(ParamSpec::integer(
                $key,
                $label,
                $g,
                $min,
                $max,
                ($def) as i32,
                $unit,
            ));
        };
    }
    macro_rules! toggle {
        ($key:literal, $label:literal, $g:ident, $def:expr) => {
            v.push(ParamSpec::toggle($key, $label, $g, $def));
        };
    }
    macro_rules! color {
        ($key:literal, $label:literal, $g:ident, $r:expr, $gg:expr, $b:expr) => {
            v.push(ParamSpec::color($key, $label, $g, [$r, $gg, $b, 255]));
        };
    }

    // ---- Shared (documented defaults and ranges) ----
    slider!("fontSize", "Font size", Text, 3.0, 80.0, 11.0, 1.0, "px");
    v.push(ParamSpec::text("charSet", "Character set", Text, crate::ramps::RAMP_STANDARD).with_help("Only the Characters mode reads the custom string directly; other glyph modes use a ramp preset."));
    slider!("coverage", "Coverage", Style, 0.0, 100.0, 100.0, 1.0, "%");
    v.push(ParamSpec::select(
        "bgMode",
        "Background",
        Style,
        &["blur", "solid", "original", "none"],
        "blur",
    ));
    slider!(
        "bgBlur",
        "Background blur",
        Style,
        0.0,
        60.0,
        8.0,
        1.0,
        "px"
    );
    slider!(
        "brightness",
        "Brightness",
        Color,
        -100.0,
        100.0,
        0.0,
        1.0,
        "%"
    );
    slider!("contrast", "Contrast", Color, 0.0, 300.0, 100.0, 1.0, "%");
    toggle!("invert", "Invert", Color, false);
    toggle!("invertImage", "Invert image", Color, false);
    slider!(
        "saturation",
        "Saturation",
        Color,
        0.0,
        200.0,
        100.0,
        1.0,
        "%"
    );
    slider!("hueShift", "Hue shift", Color, -180.0, 180.0, 0.0, 1.0, "°");
    slider!("gamma", "Gamma", Color, 0.2, 3.0, 1.0, 0.01, "");

    // ---- Colour handling ----
    v.push(ParamSpec::select(
        "colorMode",
        "Colour",
        Color,
        &["image", "palette", "mono", "duotone"],
        "image",
    ));
    let mut pal_names: Vec<&'static str> = vec!["original"];
    for p in crate::palettes::STYLE_PALETTES {
        pal_names.push(p.id);
    }
    let pal_static: &'static [&'static str] = Box::leak(pal_names.into_boxed_slice());
    v.push(ParamSpec::select(
        "palette", "Palette", Color, pal_static, "original",
    ));
    color!("fgColor", "Foreground", Color, 255, 255, 255);
    color!("bgColor", "Background", Color, 0, 0, 0);
    color!("inkColor", "Ink", Print, 17, 17, 17);
    color!("paperColor", "Paper", Print, 244, 241, 232);
    color!("groutColor", "Grout", Grid, 0, 0, 0);
    v.push(ParamSpec::text(
        "edgeChars",
        "Edge characters",
        Text,
        "/\\|-",
    ));
    toggle!("lettering", "Lettering", Print, false);

    // ---- Dither ----
    let algo_names: &'static [&'static str] = Box::leak(
        DitherAlgo::ALL
            .iter()
            .map(|a| a.id())
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let pal_ids: &'static [&'static str] = Box::leak(
        DitherPalette::ALL
            .iter()
            .map(|p| p.id())
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    v.push(ParamSpec::select(
        "ditherAlgo",
        "Algorithm",
        Dither,
        algo_names,
        "bayer8",
    ));
    v.push(ParamSpec::select(
        "ditherPalette",
        "Palette",
        Dither,
        pal_ids,
        "mono",
    ));
    slider!(
        "ditherScale",
        "Cell size",
        Dither,
        1.0,
        32.0,
        4.0,
        1.0,
        "px"
    );
    slider!(
        "ditherStrength",
        "Strength",
        Dither,
        0.0,
        100.0,
        100.0,
        1.0,
        "%"
    );
    slider!("ditherAngle", "Angle", Dither, 0.0, 90.0, 45.0, 1.0, "°");

    // ---- Tiles & grids ----
    slider!("blockSize", "Block size", Grid, 2.0, 64.0, 8.0, 1.0, "px");
    slider!("gap", "Gap", Grid, 0.0, 50.0, 15.0, 1.0, "%");
    slider!("roundness", "Roundness", Grid, 0.0, 100.0, 35.0, 1.0, "%");
    int!("quantize", "Colours", Grid, 2.0, 64.0, 8.0, "");
    slider!("edgeBias", "Edge bias", Grid, 0.0, 100.0, 50.0, 1.0, "%");
    slider!(
        "tileJitter",
        "Tile jitter",
        Grid,
        0.0,
        100.0,
        20.0,
        1.0,
        "%"
    );
    slider!(
        "studShade",
        "Stud shading",
        Grid,
        0.0,
        100.0,
        55.0,
        1.0,
        "%"
    );
    slider!("heightScale", "Height", Grid, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("angle", "Angle", Grid, -180.0, 180.0, 30.0, 1.0, "°");
    slider!("shade", "Shading", Grid, 0.0, 100.0, 60.0, 1.0, "%");
    slider!("glow", "Glow", Light, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("cellSize", "Cell size", Grid, 4.0, 128.0, 18.0, 1.0, "px");

    // ---- Print & paper ----
    slider!(
        "dotDensity",
        "Dot density",
        Print,
        1.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    int!("levels", "Levels", Print, 2.0, 32.0, 5.0, "");
    slider!(
        "inkDensity",
        "Ink density",
        Print,
        0.0,
        100.0,
        80.0,
        1.0,
        "%"
    );
    slider!(
        "misregistration",
        "Misregistration",
        Print,
        0.0,
        100.0,
        30.0,
        1.0,
        "%"
    );
    slider!("grain", "Grain", Print, 0.0, 100.0, 35.0, 1.0, "%");
    slider!("outline", "Outline", Print, 0.0, 100.0, 60.0, 1.0, "%");
    slider!(
        "screenAngle",
        "Screen angle",
        Print,
        0.0,
        90.0,
        45.0,
        1.0,
        "°"
    );
    slider!(
        "screenScale",
        "Screen size",
        Print,
        1.0,
        32.0,
        8.0,
        1.0,
        "px"
    );
    slider!("lineWidth", "Line width", Print, 0.5, 20.0, 2.0, 0.5, "px");
    slider!(
        "lineSpacing",
        "Line spacing",
        Print,
        2.0,
        64.0,
        8.0,
        1.0,
        "px"
    );
    slider!(
        "hatchAngle",
        "Hatch angle",
        Print,
        0.0,
        90.0,
        45.0,
        1.0,
        "°"
    );
    int!("hatchLayers", "Hatch layers", Print, 1.0, 8.0, 4.0, "");
    int!("panelCols", "Columns", Print, 1.0, 6.0, 3.0, "");
    int!("panelRows", "Rows", Print, 1.0, 6.0, 2.0, "");
    slider!("gridSize", "Grid size", Print, 8.0, 200.0, 40.0, 1.0, "px");
    slider!("dotSize", "Dot size", Print, 0.5, 4.0, 1.2, 0.1, "×");
    v.push(ParamSpec::select(
        "dotShape",
        "Dot shape",
        Print,
        &["circle", "square", "diamond"],
        "circle",
    ));
    slider!("jitter", "Jitter", Print, 0.0, 100.0, 40.0, 1.0, "%");
    toggle!("label", "Plate label", Geometry, true);

    // ---- Geometry ----
    slider!("strokeWidth", "Stroke", Geometry, 0.5, 20.0, 2.0, 0.5, "px");
    int!("seed", "Seed", Geometry, 0.0, 9999.0, 1, "");
    int!("zoom", "Zoom", Geometry, 1.0, 100.0, 35, "%");
    slider!("twist", "Twist", Warp, -360.0, 360.0, 60.0, 1.0, "°");
    slider!("centerX", "Centre X", Warp, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("centerY", "Centre Y", Warp, 0.0, 100.0, 50.0, 1.0, "%");
    int!("depth", "Depth", Geometry, 1.0, 8.0, 4, "");
    int!("flowLength", "Length", Geometry, 2.0, 100.0, 24, "");
    slider!("flowStep", "Step", Geometry, 1.0, 8.0, 2.0, 0.5, "px");
    slider!("flowWidth", "Width", Geometry, 0.5, 10.0, 1.5, 0.5, "px");
    v.push(ParamSpec::select(
        "field",
        "Field",
        Geometry,
        &["gradient", "structure", "noise"],
        "gradient",
    ));
    slider!("nodeSize", "Node size", Geometry, 0.5, 16.0, 3.0, 0.5, "px");
    slider!(
        "contourInterval",
        "Contour interval",
        Geometry,
        1.0,
        50.0,
        5.0,
        1.0,
        "%"
    );
    v.push(ParamSpec::select(
        "formVariant",
        "Form",
        Geometry,
        &[
            "circle", "square", "triangle", "hexagon", "capsule", "ring", "star",
        ],
        "circle",
    ));
    slider!("horizon", "Horizon", Geometry, 0.0, 100.0, 45.0, 1.0, "%");
    slider!(
        "perspective",
        "Perspective",
        Geometry,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );

    // ---- Distort / warp ----
    slider!("strength", "Strength", Warp, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("amount", "Amount", Warp, -100.0, 100.0, 50.0, 1.0, "%");
    slider!("radius", "Radius", Warp, 1.0, 100.0, 50.0, 1.0, "%");
    slider!("wavelength", "Wavelength", Warp, 2.0, 64.0, 12.0, 1.0, "px");
    v.push(ParamSpec::select(
        "direction",
        "Direction",
        Warp,
        &["horizontal", "vertical", "both"],
        "horizontal",
    ));
    int!("ridges", "Ridges", Warp, 1.0, 40.0, 8, "");
    slider!("rotation", "Rotation", Warp, 0.0, 360.0, 0.0, 1.0, "°");
    v.push(ParamSpec::select(
        "mode",
        "Mode",
        Warp,
        &["toPolar", "fromPolar"],
        "toPolar",
    ));
    slider!("period", "Period", Warp, 2.0, 64.0, 16.0, 1.0, "px");

    // ---- Blur / focus ----
    slider!("blurRadius", "Radius", Blur, 0.0, 60.0, 8.0, 0.5, "px");
    slider!("blurAngle", "Angle", Blur, 0.0, 180.0, 30.0, 1.0, "°");
    slider!("focusY", "Focus line", Blur, 0.0, 100.0, 50.0, 1.0, "%");
    slider!(
        "focusWidth",
        "Focus width",
        Blur,
        1.0,
        100.0,
        25.0,
        1.0,
        "%"
    );
    slider!("focusFalloff", "Falloff", Blur, 1.0, 100.0, 30.0, 1.0, "%");

    // ---- Glitch / signal ----
    slider!("curvature", "Curvature", Glitch, 0.0, 100.0, 35.0, 1.0, "%");
    slider!(
        "scanlineIntensity",
        "Scanline intensity",
        Glitch,
        0.0,
        100.0,
        40.0,
        1.0,
        "%"
    );
    slider!(
        "scanlineDensity",
        "Scanline density",
        Glitch,
        40.0,
        1200.0,
        240.0,
        10.0,
        "lines"
    );
    slider!("phosphor", "Phosphor", Glitch, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("noiseAmount", "Noise", Glitch, 0.0, 100.0, 20.0, 1.0, "%");
    slider!("threshold", "Threshold", Glitch, 0.0, 100.0, 50.0, 1.0, "%");
    slider!(
        "sortLength",
        "Sort length",
        Glitch,
        1.0,
        100.0,
        30.0,
        1.0,
        "%"
    );
    int!("sliceCount", "Slices", Glitch, 1.0, 100.0, 20, "");
    slider!("shiftAmount", "Shift", Glitch, 0.0, 100.0, 30.0, 1.0, "%");
    slider!(
        "rgbShift",
        "Channel offset",
        Glitch,
        0.0,
        100.0,
        10.0,
        0.5,
        "px"
    );
    slider!(
        "blockCorruption",
        "Block corruption",
        Glitch,
        0.0,
        100.0,
        20.0,
        1.0,
        "%"
    );
    slider!(
        "temperature",
        "Temperature",
        Glitch,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );

    // ---- Light / colour ----
    slider!("sweep", "Sweep", Light, 0.0, 360.0, 0.0, 1.0, "°");
    slider!("intensity", "Intensity", Light, 0.0, 100.0, 60.0, 1.0, "%");
    int!("beams", "Beams", Light, 1.0, 12.0, 5, "");
    slider!("sparkle", "Sparkle", Light, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("hue", "Hue", Light, 0.0, 360.0, 200.0, 1.0, "°");
    slider!(
        "lightSpeed",
        "Light speed",
        Motion,
        0.0,
        100.0,
        40.0,
        1.0,
        "%"
    );
    color!("targetColorA", "Colour A", Color, 26, 43, 109);
    color!("targetColorB", "Colour B", Color, 255, 179, 71);
    slider!(
        "dispersion",
        "Dispersion",
        Light,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    slider!(
        "windAngle",
        "Wind angle",
        Motion,
        0.0,
        360.0,
        30.0,
        1.0,
        "°"
    );
    slider!(
        "windSpeed",
        "Wind speed",
        Motion,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    int!("symmetry", "Symmetry", Light, 2.0, 16.0, 6, "");
    slider!(
        "glowRadius",
        "Glow radius",
        Light,
        1.0,
        40.0,
        8.0,
        1.0,
        "px"
    );
    slider!("vignette", "Vignette", Light, 0.0, 100.0, 30.0, 1.0, "%");
    slider!(
        "animSpeed",
        "Animation speed",
        Motion,
        0.0,
        200.0,
        100.0,
        1.0,
        "%"
    );

    // ---- Glass ----
    slider!("frost", "Frost", Glass, 0.0, 100.0, 70.0, 1.0, "%");
    color!("tintColor", "Tint", Glass, 255, 255, 255);
    slider!(
        "tintAmount",
        "Tint amount",
        Glass,
        0.0,
        100.0,
        25.0,
        1.0,
        "%"
    );
    slider!("specular", "Specular", Glass, 0.0, 100.0, 60.0, 1.0, "%");
    slider!("bevel", "Bevel", Glass, 0.0, 100.0, 50.0, 1.0, "%");
    v.push(ParamSpec::select(
        "crackPattern",
        "Crack pattern",
        Glass,
        &["radial", "voronoi", "web"],
        "radial",
    ));
    int!("fragments", "Fragments", Glass, 2.0, 64.0, 12, "");
    slider!(
        "refraction",
        "Refraction",
        Glass,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    slider!(
        "facetSize",
        "Facet size",
        Glass,
        4.0,
        128.0,
        24.0,
        1.0,
        "px"
    );
    slider!(
        "bubbleDensity",
        "Bubble density",
        Glass,
        0.0,
        100.0,
        40.0,
        1.0,
        "%"
    );
    v.push(ParamSpec::select(
        "glassStyle",
        "Glass style",
        Glass,
        &[
            "cross", "hammered", "diamond", "hexagon", "ripple", "crackle", "chevron", "seedy",
            "pixel", "jello",
        ],
        "cross",
    ));

    // ---- Material ----
    slider!("scale", "Scale", Material, 1.0, 100.0, 30.0, 1.0, "%");
    slider!(
        "amplitude",
        "Amplitude",
        Material,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    slider!("shimmer", "Shimmer", Material, 0.0, 60.0, 20.0, 1.0, "%");
    slider!("relief", "Relief", Material, 0.0, 100.0, 60.0, 1.0, "%");
    slider!("texture", "Texture", Material, 0.0, 100.0, 50.0, 1.0, "%");
    slider!("metallic", "Metallic", Material, 0.0, 100.0, 80.0, 1.0, "%");
    slider!(
        "roughness",
        "Roughness",
        Material,
        0.0,
        100.0,
        20.0,
        1.0,
        "%"
    );
    slider!(
        "thickness",
        "Thickness",
        Material,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    slider!(
        "veinAmount",
        "Veining",
        Material,
        0.0,
        100.0,
        50.0,
        1.0,
        "%"
    );
    slider!("glowStrength", "Glow", Material, 0.0, 100.0, 60.0, 1.0, "%");

    v
}

pub fn style_specs() -> &'static [ParamSpec] {
    static SPECS: OnceLock<Vec<ParamSpec>> = OnceLock::new();
    SPECS.get_or_init(build)
}

pub fn spec(key: &str) -> Option<&'static ParamSpec> {
    style_specs().iter().find(|s| s.key == key)
}

pub fn default_params() -> BTreeMap<String, Value> {
    style_specs()
        .iter()
        .map(|s| (s.key.to_string(), s.default.clone()))
        .collect()
}

/// Coerce and clamp a single parameter against the catalogue.
pub fn coerce_param(key: &str, value: &Value) -> Result<Value, crate::error::GlyphError> {
    let spec = spec(key).ok_or_else(|| crate::error::GlyphError::unknown_parameter(key))?;
    spec.coerce(value)
        .map_err(|reason| crate::error::GlyphError::invalid_parameter(key, reason))
}

/// Whether `key` is a numeric slider spec (for quick +/- stepping in the UI).
pub fn is_numeric(key: &str) -> bool {
    matches!(spec(key).map(|s| &s.control), Some(Control::Slider { .. }))
}
