//! The 91 render modes, their categories and tiers.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Free,
    Pro,
}

impl Tier {
    pub fn is_free(self) -> bool {
        self == Tier::Free
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    AsciiAndText,
    PixelAndBlocks,
    PrintAndPaper,
    Geometric,
    Distort,
    BlurAndFocus,
    GlitchAndSignal,
    LightAndColour,
    Glass,
    MaterialAndTexture,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::AsciiAndText,
        Category::PixelAndBlocks,
        Category::PrintAndPaper,
        Category::Geometric,
        Category::Distort,
        Category::BlurAndFocus,
        Category::GlitchAndSignal,
        Category::LightAndColour,
        Category::Glass,
        Category::MaterialAndTexture,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Category::AsciiAndText => "asciiText",
            Category::PixelAndBlocks => "pixelBlocks",
            Category::PrintAndPaper => "printPaper",
            Category::Geometric => "geometric",
            Category::Distort => "distort",
            Category::BlurAndFocus => "blurFocus",
            Category::GlitchAndSignal => "glitchSignal",
            Category::LightAndColour => "lightColor",
            Category::Glass => "glass",
            Category::MaterialAndTexture => "materialTexture",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::AsciiAndText => "ASCII and Text",
            Category::PixelAndBlocks => "Pixel and Blocks",
            Category::PrintAndPaper => "Print and Paper",
            Category::Geometric => "Geometric",
            Category::Distort => "Distort",
            Category::BlurAndFocus => "Blur and Focus",
            Category::GlitchAndSignal => "Glitch and Signal",
            Category::LightAndColour => "Light and Colour",
            Category::Glass => "Glass",
            Category::MaterialAndTexture => "Material and Texture",
        }
    }
}

/// How a mode lays pixels down. Drives shared behaviour such as Coverage and
/// whether per-glyph effects (Character Bloom / Character Chromatic) apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Glyph modes drawing characters or dither marks on a cell grid.
    CharGrid,
    /// Modes drawing rounded/dithered colour tiles; Coverage culls dark cells.
    ColorTile,
    /// Print/paper modes rendered per pixel or per screen cell.
    Print,
    /// Vector/geometric drawing on a grid.
    Geometric,
    /// Full-frame image processing with no grid.
    Gridless,
}

impl Family {
    pub fn uses_cell_grid(self) -> bool {
        matches!(
            self,
            Family::CharGrid | Family::ColorTile | Family::Geometric
        )
    }

    /// Character Bloom and Character Chromatic exist only for glyph modes.
    pub fn supports_char_fx(self) -> bool {
        self == Family::CharGrid
    }
}

macro_rules! modes {
    ($( $variant:ident => ($id:literal, $name:literal, $cat:ident, $tier:ident, $fam:ident) ),* $(,)?) => {
        /// Engine-level identity of a look (`state.renderMode`).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub enum RenderMode {
            $( $variant, )*
        }

        impl RenderMode {
            pub const ALL: &'static [RenderMode] = &[ $( RenderMode::$variant, )* ];

            pub fn id(self) -> &'static str {
                match self { $( RenderMode::$variant => $id, )* }
            }

            pub fn name(self) -> &'static str {
                match self { $( RenderMode::$variant => $name, )* }
            }

            pub fn category(self) -> Category {
                match self { $( RenderMode::$variant => Category::$cat, )* }
            }

            pub const fn tier(self) -> Tier {
                match self { $( RenderMode::$variant => Tier::$tier, )* }
            }

            pub fn family(self) -> Family {
                match self { $( RenderMode::$variant => Family::$fam, )* }
            }

            pub fn from_id(id: &str) -> Option<RenderMode> {
                match id { $( $id => Some(RenderMode::$variant), )* _ => None }
            }
        }
    };
}

modes! {
    // ASCII and Text (6)
    Characters => ("characters", "Characters", AsciiAndText, Free, CharGrid),
    AsciiStudio => ("asciiStudio", "ASCII Studio", AsciiAndText, Pro, CharGrid),
    BlockChars => ("block-chars", "Block", AsciiAndText, Free, CharGrid),
    Dots => ("dots", "Dots", AsciiAndText, Free, CharGrid),
    Mixed => ("mixed", "Mixed", AsciiAndText, Free, CharGrid),
    Braille => ("braille", "Braille", AsciiAndText, Free, CharGrid),
    // Pixel and Blocks (6)
    Pixel => ("pixel", "Pixel Art", PixelAndBlocks, Free, ColorTile),
    Mosaic => ("mosaic", "Mosaic", PixelAndBlocks, Free, ColorTile),
    Lego => ("lego", "LEGO", PixelAndBlocks, Free, ColorTile),
    Voxel => ("3d", "Voxel", PixelAndBlocks, Free, ColorTile),
    HexMosaic => ("hexmosaic", "Hex Mosaic", PixelAndBlocks, Pro, ColorTile),
    LedMatrix => ("ledmatrix", "LED Matrix", PixelAndBlocks, Pro, ColorTile),
    // Print and Paper (15)
    Dither => ("dither", "Dither", PrintAndPaper, Free, Print),
    Stippling => ("stippling", "Stippling", PrintAndPaper, Pro, Print),
    Risograph => ("risograph", "Risograph", PrintAndPaper, Pro, Print),
    Comic => ("comic", "Comic", PrintAndPaper, Pro, Print),
    Sketch => ("sketch", "Sketch", PrintAndPaper, Pro, Print),
    Engraving => ("engraving", "Engraving", PrintAndPaper, Pro, Print),
    Warhol => ("warhol", "Warhol", PrintAndPaper, Pro, Print),
    Blueprint => ("blueprint", "Cyanotype", PrintAndPaper, Pro, Print),
    Halftone => ("halftone", "Halftone", PrintAndPaper, Pro, Print),
    Ukiyoe => ("ukiyoe", "Woodblock", PrintAndPaper, Pro, Print),
    Posterize => ("posterize", "Posterize", PrintAndPaper, Pro, Print),
    Mezzotint => ("mezzotint", "Mezzotint", PrintAndPaper, Pro, Print),
    Pointillize => ("pointillize", "Pointillize", PrintAndPaper, Pro, Print),
    Crosshatch => ("crosshatch", "Crosshatch", PrintAndPaper, Pro, Print),
    HalftoneCmyk => ("halftonecmyk", "CMYK Drops", PrintAndPaper, Pro, Print),
    // Geometric (15)
    Cross => ("cross", "Cross", Geometric, Free, Geometric),
    Diamond => ("diamond", "Diamond", Geometric, Free, Geometric),
    Lines => ("lines", "Lines", Geometric, Free, Geometric),
    Diagonal => ("diagonal", "Diagonal", Geometric, Free, Geometric),
    Specimen => ("specimen", "Specimen", Geometric, Pro, Geometric),
    LowPoly => ("lowpoly", "Low Poly", Geometric, Pro, Geometric),
    Droste => ("droste", "Droste", Geometric, Pro, Geometric),
    Truchet => ("truchet", "Truchet", Geometric, Pro, Geometric),
    IsoExtrude => ("isoextrude", "Iso Extrude", Geometric, Pro, Geometric),
    FlowField => ("flowfield", "Flow Field", Geometric, Pro, Geometric),
    Lattice => ("lattice", "Lattice", Geometric, Pro, Geometric),
    Topography => ("topography", "Topography", Geometric, Pro, Geometric),
    Forms => ("forms", "Forms", Geometric, Pro, Geometric),
    Schematic => ("schematic", "Schematic", Geometric, Pro, Geometric),
    NeonGrid => ("neongrid", "Neon Grid", Geometric, Pro, Geometric),
    // Distort (8)
    Smudge => ("smudge", "Smudge", Distort, Pro, Gridless),
    Pinch => ("pinch", "Pinch", Distort, Pro, Gridless),
    Spherize => ("spherize", "Spherize", Distort, Pro, Gridless),
    Twirl => ("twirl", "Twirl", Distort, Pro, Gridless),
    Ripple => ("ripple", "ZigZag", Distort, Pro, Gridless),
    Zigzag => ("zigzag", "Ripple", Distort, Pro, Gridless),
    Polar => ("polar", "Polar", Distort, Pro, Gridless),
    Shear => ("shear", "Shear", Distort, Pro, Gridless),
    // Blur and Focus (4)
    MotionBlur => ("motionblur", "Motion Blur", BlurAndFocus, Pro, Gridless),
    TiltShift => ("tiltshift", "Tilt-Shift", BlurAndFocus, Pro, Gridless),
    GaussianBlur => ("gaussianblur", "Gaussian Blur", BlurAndFocus, Pro, Gridless),
    RadialBlur => ("radialblur", "Radial Blur", BlurAndFocus, Pro, Gridless),
    // Glitch and Signal (10)
    Crt => ("crt", "CRT Screen", GlitchAndSignal, Pro, Gridless),
    PixelSort => ("pixelsort", "Pixel Sort", GlitchAndSignal, Pro, Gridless),
    Forensics => ("forensics", "Forensics", GlitchAndSignal, Pro, Gridless),
    Glitch => ("glitch", "Digital Distortion", GlitchAndSignal, Pro, Gridless),
    Datamosh => ("datamosh", "Datamosh", GlitchAndSignal, Pro, Gridless),
    Lofi => ("lofi", "Lo-fi", GlitchAndSignal, Pro, Gridless),
    RgbSplit => ("rgbsplit", "RGB Split", GlitchAndSignal, Pro, Gridless),
    Scanline => ("scanline", "Scanline", GlitchAndSignal, Pro, Gridless),
    Thermal => ("thermal", "Thermal", GlitchAndSignal, Pro, Gridless),
    Beacon => ("beacon", "Beacon", GlitchAndSignal, Pro, Gridless),
    // Light and Colour (11)
    Disco => ("disco", "Disco", LightAndColour, Free, Gridless),
    Anaglyph => ("anaglyph", "Anaglyph 3D", LightAndColour, Pro, Gridless),
    GradientMap => ("gradientmap", "Gradient Map", LightAndColour, Pro, Gridless),
    Prism => ("prism", "Prism", LightAndColour, Pro, Gridless),
    Dreamdust => ("dreamdust", "Dreamdust", LightAndColour, Pro, Gridless),
    LightWind => ("lightwind", "Light Wind", LightAndColour, Pro, Gridless),
    Starburst => ("starburst", "Kaleidoscope", LightAndColour, Pro, Gridless),
    Warpbloom => ("warpbloom", "Warpbloom", LightAndColour, Pro, Gridless),
    Duotone => ("duotone", "Duotone", LightAndColour, Pro, Gridless),
    EdgeGlow => ("edgeglow", "Edge Glow", LightAndColour, Pro, Gridless),
    Lens => ("lens", "Aberration", LightAndColour, Pro, Gridless),
    // Glass (7 modes, 16 tiles)
    FrostedGlass => ("frostedglass", "Frosted Glass", Glass, Pro, Gridless),
    StainedGlass => ("stainedglass", "Tinted Glass", Glass, Pro, Gridless),
    Shatter => ("shatter", "Shatter", Glass, Pro, Gridless),
    Vitrine => ("vitrine", "Vitrine", Glass, Pro, Gridless),
    GlassOrb => ("glassorb", "Glass Orb", Glass, Pro, Gridless),
    FlutedGlass => ("flutedglass", "Fluted Glass", Glass, Pro, Gridless),
    LiquidGlass => ("liquidglass", "Liquid Glass", Glass, Pro, Gridless),
    // Material and Texture (9)
    Waves => ("waves", "Waves", MaterialAndTexture, Pro, Gridless),
    OilPaint => ("oilpaint", "Oil Paint", MaterialAndTexture, Pro, Gridless),
    Watercolor => ("watercolor", "Watercolor", MaterialAndTexture, Pro, Gridless),
    Chrome => ("chrome", "Chrome", MaterialAndTexture, Pro, Gridless),
    ThinFilm => ("thinfilm", "Thin-Film", MaterialAndTexture, Pro, Gridless),
    Marble => ("marble", "Marble", MaterialAndTexture, Pro, Gridless),
    Molten => ("molten", "Molten Metal", MaterialAndTexture, Pro, Gridless),
    Crystallize => ("crystallize", "Crystallize", MaterialAndTexture, Pro, Gridless),
    Emboss => ("emboss", "Emboss", MaterialAndTexture, Pro, Gridless),
}

#[allow(clippy::derivable_impls)]
impl Default for RenderMode {
    fn default() -> Self {
        RenderMode::Characters
    }
}

impl fmt::Display for RenderMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for RenderMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        RenderMode::from_id(s).ok_or_else(|| format!("unknown render mode `{s}`"))
    }
}

impl RenderMode {
    pub fn is_free(self) -> bool {
        self.tier().is_free()
    }

    pub fn modes_in(category: Category) -> Vec<RenderMode> {
        Self::ALL
            .iter()
            .copied()
            .filter(|m| m.category() == category)
            .collect()
    }

    /// Free fallback used when a Pro style appears in a recipe on a free tier.
    pub fn free_fallback(self) -> RenderMode {
        if self.is_free() {
            self
        } else {
            RenderMode::Characters
        }
    }

    /// Modes that draw on-canvas draggable handles (documented list of ten).
    pub fn has_handles(self) -> bool {
        matches!(
            self,
            RenderMode::Shatter
                | RenderMode::TiltShift
                | RenderMode::Droste
                | RenderMode::Pinch
                | RenderMode::Spherize
                | RenderMode::Twirl
                | RenderMode::Zigzag
                | RenderMode::Ripple
                | RenderMode::RadialBlur
                | RenderMode::IsoExtrude
        )
    }

    /// Whether the mode animates on a still source (animated export offered).
    pub fn is_animated(self) -> bool {
        matches!(
            self,
            RenderMode::Waves
                | RenderMode::Molten
                | RenderMode::Dreamdust
                | RenderMode::LightWind
                | RenderMode::NeonGrid
                | RenderMode::FlowField
                | RenderMode::Disco
                | RenderMode::Crt
                | RenderMode::Glitch
                | RenderMode::RgbSplit
                | RenderMode::Datamosh
                | RenderMode::Beacon
                | RenderMode::Zigzag
                | RenderMode::Twirl
                | RenderMode::Warpbloom
                | RenderMode::ThinFilm
                | RenderMode::Marble
                | RenderMode::Starburst
                | RenderMode::PixelSort
                | RenderMode::Scanline
        )
    }

    /// Mode-specific parameter keys this mode actually reads (beyond the
    /// shared set). Used to build per-mode panels and to document contracts.
    pub fn extra_param_keys(self) -> &'static [&'static str] {
        use RenderMode::*;
        match self {
            Characters => &["charSet", "fontSize", "coverage", "colorMode", "fgColor"],
            AsciiStudio => &["fontSize", "coverage", "colorMode", "fgColor", "edgeChars"],
            BlockChars => &["fontSize", "coverage", "colorMode", "fgColor"],
            Dots => &["fontSize", "coverage", "colorMode", "fgColor"],
            Mixed => &["charSet", "fontSize", "coverage", "colorMode", "fgColor"],
            Braille => &["fontSize", "coverage", "colorMode", "fgColor"],
            Pixel => &[
                "blockSize",
                "gap",
                "roundness",
                "quantize",
                "palette",
                "edgeBias",
            ],
            Mosaic => &["blockSize", "gap", "groutColor", "tileJitter", "palette"],
            Lego => &["blockSize", "gap", "roundness", "palette", "studShade"],
            Voxel => &["blockSize", "heightScale", "angle", "shade", "gap"],
            HexMosaic => &["blockSize", "gap", "groutColor", "palette"],
            LedMatrix => &["blockSize", "gap", "roundness", "glow", "palette"],
            Dither => &[
                "ditherAlgo",
                "ditherPalette",
                "ditherScale",
                "ditherStrength",
                "ditherAngle",
                "colorMode",
            ],
            Stippling => &[
                "blockSize",
                "dotDensity",
                "ditherAlgo",
                "inkColor",
                "paperColor",
                "seed",
            ],
            Risograph => &[
                "levels",
                "inkDensity",
                "paperColor",
                "misregistration",
                "grain",
                "palette",
            ],
            Comic => &[
                "levels",
                "outline",
                "screenAngle",
                "screenScale",
                "inkColor",
                "paperColor",
            ],
            Sketch => &["lineWidth", "grain", "paperColor", "levels", "lettering"],
            Engraving => &[
                "lineSpacing",
                "lineWidth",
                "hatchAngle",
                "inkColor",
                "paperColor",
            ],
            Warhol => &["panelCols", "panelRows", "levels", "palette", "paperColor"],
            Blueprint => &[
                "levels",
                "outline",
                "paperColor",
                "inkColor",
                "grain",
                "gridSize",
            ],
            Halftone => &[
                "dotSize",
                "screenAngle",
                "dotShape",
                "screenScale",
                "levels",
                "inkColor",
                "paperColor",
            ],
            Ukiyoe => &["levels", "outline", "paperColor", "grain", "palette"],
            Posterize => &["levels", "palette", "quantize"],
            Mezzotint => &["levels", "grain", "inkColor", "paperColor", "seed"],
            Pointillize => &["blockSize", "dotSize", "jitter", "palette"],
            Crosshatch => &[
                "lineSpacing",
                "lineWidth",
                "hatchLayers",
                "inkColor",
                "paperColor",
            ],
            HalftoneCmyk => &["screenScale", "screenAngle", "inkDensity", "paperColor"],
            Cross => &["blockSize", "strokeWidth", "colorMode", "fgColor"],
            Diamond => &["blockSize", "strokeWidth", "colorMode", "fgColor"],
            Lines => &["blockSize", "lineWidth", "colorMode", "fgColor"],
            Diagonal => &[
                "blockSize",
                "lineWidth",
                "hatchAngle",
                "colorMode",
                "fgColor",
            ],
            Specimen => &["blockSize", "paperColor", "inkColor", "outline", "label"],
            LowPoly => &["cellSize", "seed", "outline", "levels", "edgeBias"],
            Droste => &["zoom", "twist", "centerX", "centerY", "depth"],
            Truchet => &["cellSize", "strokeWidth", "seed", "palette"],
            IsoExtrude => &["blockSize", "heightScale", "angle", "shade", "outline"],
            FlowField => &["flowLength", "flowStep", "flowWidth", "seed", "field"],
            Lattice => &["cellSize", "strokeWidth", "nodeSize", "levels"],
            Topography => &[
                "contourInterval",
                "lineWidth",
                "levels",
                "paperColor",
                "inkColor",
            ],
            Forms => &["formVariant", "blockSize", "shade", "levels", "palette"],
            Schematic => &["cellSize", "strokeWidth", "seed", "background"],
            NeonGrid => &["horizon", "perspective", "glow", "palette", "blockSize"],
            Smudge => &["strength", "radius", "amount"],
            Pinch => &["amount", "radius", "centerX", "centerY"],
            Spherize => &["amount", "radius", "centerX", "centerY"],
            Twirl => &["twist", "radius", "centerX", "centerY"],
            Ripple => &["amount", "wavelength", "direction"],
            Zigzag => &["amount", "ridges", "radius", "centerX", "centerY"],
            Polar => &["rotation", "mode"],
            Shear => &["amount", "period"],
            MotionBlur => &["blurRadius", "blurAngle"],
            TiltShift => &["blurRadius", "focusY", "focusWidth", "focusFalloff"],
            GaussianBlur => &["blurRadius"],
            RadialBlur => &["blurRadius", "centerX", "centerY", "zoom"],
            Crt => &[
                "curvature",
                "curvature",
                "scanlineIntensity",
                "scanlineDensity",
                "phosphor",
                "glow",
                "noiseAmount",
            ],
            PixelSort => &["threshold", "sortLength", "direction", "brightness"],
            Forensics => &["levels", "noiseAmount", "outline", "grain", "tint"],
            Glitch => &[
                "sliceCount",
                "shiftAmount",
                "rgbShift",
                "seed",
                "blockCorruption",
            ],
            Datamosh => &["shiftAmount", "sliceCount", "blockSize", "seed"],
            Lofi => &["blockSize", "quantize", "noiseAmount", "grain", "levels"],
            RgbSplit => &["rgbShift", "angle", "radial"],
            Scanline => &["scanlineDensity", "scanlineIntensity", "brightness"],
            Thermal => &["blurRadius", "levels", "temperature", "invert"],
            Beacon => &["sweep", "glow", "threshold", "intensity", "palette"],
            Disco => &["beams", "sparkle", "hue", "intensity", "lightSpeed"],
            Anaglyph => &["rgbShift", "angle"],
            GradientMap => &["targetColorA", "targetColorB", "levels", "gamma"],
            Prism => &["dispersion", "amount", "intensity"],
            Dreamdust => &["sparkle", "glow", "intensity", "hue"],
            LightWind => &["windAngle", "windSpeed", "intensity", "glow"],
            Starburst => &["symmetry", "seed", "intensity", "glow"],
            Warpbloom => &["twist", "radius", "glow", "intensity"],
            Duotone => &["targetColorA", "targetColorB", "levels", "gamma"],
            EdgeGlow => &["threshold", "glowRadius", "intensity", "hue", "palette"],
            Lens => &["amount", "dispersion", "vignette"],
            FrostedGlass => &["frost", "tintColor", "tintAmount", "grain", "specular"],
            StainedGlass => &["cellSize", "lineWidth", "bevel", "tintAmount", "glow"],
            Shatter => &[
                "centerX",
                "centerY",
                "crackPattern",
                "fragments",
                "bevel",
                "intensity",
            ],
            Vitrine => &["bevel", "refraction", "specular", "tintColor", "tintAmount"],
            GlassOrb => &["refraction", "radius", "centerX", "centerY", "specular"],
            FlutedGlass => &["facetSize", "refraction", "specular", "tintAmount"],
            LiquidGlass => &[
                "glassStyle",
                "refraction",
                "facetSize",
                "bubbleDensity",
                "tintColor",
                "tintAmount",
                "bevel",
                "specular",
            ],
            Waves => &["scale", "amplitude", "refraction", "shimmer", "intensity"],
            OilPaint => &["scale", "relief", "texture", "levels"],
            Watercolor => &["scale", "texture", "relief", "levels", "grain"],
            Chrome => &["scale", "relief", "metallic", "roughness", "intensity"],
            ThinFilm => &["thickness", "shimmer", "intensity", "scale"],
            Marble => &["veinAmount", "scale", "texture", "intensity", "palette"],
            Molten => &["glowStrength", "scale", "texture", "intensity", "threshold"],
            Crystallize => &["facetSize", "bevel", "sparkle", "relief", "palette"],
            Emboss => &["relief", "metallic", "scale", "intensity", "levels"],
        }
    }
}
