//! The style browser: 100 tiles covering 91 render modes.
//!
//! Tiles are not modes. A tile pins parameters over the mode defaults
//! (`glassStyle` for the ten liquid-glass tiles). Lookups by mode are used when
//! reading/writing engine state; lookups by tile are used by the picker.

use crate::mode::{Category, RenderMode, Tier};

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub id: &'static str,
    pub name: &'static str,
    pub mode: RenderMode,
    pub tier: Tier,
    /// Parameters pinned over the mode defaults. Values are string literals
    /// validated against the parameter spec when the tile is selected.
    pub pinned: &'static [(&'static str, &'static str)],
}

impl Tile {
    pub fn category(&self) -> Category {
        self.mode.category()
    }
}

const fn t(id: &'static str, name: &'static str, mode: RenderMode) -> Tile {
    Tile {
        id,
        name,
        mode,
        tier: mode.tier(),
        pinned: &[],
    }
}

const fn tp(
    id: &'static str,
    name: &'static str,
    mode: RenderMode,
    pinned: &'static [(&'static str, &'static str)],
) -> Tile {
    Tile {
        id,
        name,
        mode,
        tier: mode.tier(),
        pinned,
    }
}

use RenderMode::*;

const LIQUID: [(&str, &str); 1] = [("glassStyle", "cross")];
const LIQUID_HAMMERED: [(&str, &str); 1] = [("glassStyle", "hammered")];
const LIQUID_DIAMOND: [(&str, &str); 1] = [("glassStyle", "diamond")];
const LIQUID_HEX: [(&str, &str); 1] = [("glassStyle", "hexagon")];
const LIQUID_RIPPLE: [(&str, &str); 1] = [("glassStyle", "ripple")];
const LIQUID_CRACKLE: [(&str, &str); 1] = [("glassStyle", "crackle")];
const LIQUID_CHEVRON: [(&str, &str); 1] = [("glassStyle", "chevron")];
const LIQUID_SEEDY: [(&str, &str); 1] = [("glassStyle", "seedy")];
const LIQUID_PIXEL: [(&str, &str); 1] = [("glassStyle", "pixel")];
const LIQUID_JELLO: [(&str, &str); 1] = [("glassStyle", "jello")];

pub const TILES: &[Tile] = &[
    // ---- ASCII and Text (6) ----
    t("characters", "Characters", Characters),
    t("ascii-studio", "ASCII Studio", AsciiStudio),
    t("blocks", "Block", BlockChars),
    t("dots", "Dots", Dots),
    t("mixed", "Mixed", Mixed),
    t("braille", "Braille", Braille),
    // ---- Pixel and Blocks (6) ----
    t("pixel", "Pixel Art", Pixel),
    t("mosaic", "Mosaic", Mosaic),
    t("lego", "LEGO", Lego),
    t("voxel", "Voxel", Voxel),
    t("hex-mosaic", "Hex Mosaic", HexMosaic),
    t("led-matrix", "LED Matrix", LedMatrix),
    // ---- Print and Paper (15) ----
    t("dither", "Dither", Dither),
    t("stippling", "Stippling", Stippling),
    t("risograph", "Risograph", Risograph),
    t("comic", "Comic", Comic),
    t("sketch", "Sketch", Sketch),
    t("engraving", "Engraving", Engraving),
    t("warhol", "Warhol", Warhol),
    t("cyanotype", "Cyanotype", Blueprint),
    t("halftone", "Halftone", Halftone),
    t("woodblock", "Woodblock", Ukiyoe),
    t("posterize", "Posterize", Posterize),
    t("mezzotint", "Mezzotint", Mezzotint),
    t("pointillize", "Pointillize", Pointillize),
    t("crosshatch", "Crosshatch", Crosshatch),
    t("cmyk-drops", "CMYK Drops", HalftoneCmyk),
    // ---- Geometric (15) ----
    t("cross", "Cross", Cross),
    t("diamond", "Diamond", Diamond),
    t("lines", "Lines", Lines),
    t("diagonal", "Diagonal", Diagonal),
    t("specimen", "Specimen", Specimen),
    t("low-poly", "Low Poly", LowPoly),
    t("droste", "Droste", Droste),
    t("truchet", "Truchet", Truchet),
    t("iso-extrude", "Iso Extrude", IsoExtrude),
    t("flow-field", "Flow Field", FlowField),
    t("lattice", "Lattice", Lattice),
    t("topography", "Topography", Topography),
    t("forms", "Forms", Forms),
    t("schematic", "Schematic", Schematic),
    t("neon-grid", "Neon Grid", NeonGrid),
    // ---- Distort (8) ----
    t("smudge", "Smudge", Smudge),
    t("pinch", "Pinch", Pinch),
    t("spherize", "Spherize", Spherize),
    t("twirl", "Twirl", Twirl),
    t("zigzag", "ZigZag", Ripple),
    t("ripple", "Ripple", Zigzag),
    t("polar", "Polar", Polar),
    t("shear", "Shear", Shear),
    // ---- Blur and Focus (4) ----
    t("motion-blur", "Motion Blur", MotionBlur),
    t("tilt-shift", "Tilt-Shift", TiltShift),
    t("gaussian-blur", "Gaussian Blur", GaussianBlur),
    t("radial-blur", "Radial Blur", RadialBlur),
    // ---- Glitch and Signal (10) ----
    t("crt", "CRT Screen", Crt),
    t("pixel-sort", "Pixel Sort", PixelSort),
    t("forensics", "Forensics", Forensics),
    t("digital-distortion", "Digital Distortion", Glitch),
    t("datamosh", "Datamosh", Datamosh),
    t("lofi", "Lo-fi", Lofi),
    t("rgb-split", "RGB Split", RgbSplit),
    t("scanline", "Scanline", Scanline),
    t("thermal", "Thermal", Thermal),
    t("beacon", "Beacon", Beacon),
    // ---- Light and Colour (11) ----
    t("disco", "Disco", Disco),
    t("anaglyph", "Anaglyph 3D", Anaglyph),
    t("gradient-map", "Gradient Map", GradientMap),
    t("prism", "Prism", Prism),
    t("dreamdust", "Dreamdust", Dreamdust),
    t("light-wind", "Light Wind", LightWind),
    t("kaleidoscope", "Kaleidoscope", Starburst),
    t("warpbloom", "Warpbloom", Warpbloom),
    t("duotone", "Duotone", Duotone),
    t("edge-glow", "Edge Glow", EdgeGlow),
    t("aberration", "Aberration", Lens),
    // ---- Glass (16 tiles, 7 modes) ----
    t("frosted-glass", "Frosted Glass", FrostedGlass),
    t("tinted-glass", "Tinted Glass", StainedGlass),
    t("shatter", "Shatter", Shatter),
    t("vitrine", "Vitrine", Vitrine),
    t("glass-orb", "Glass Orb", GlassOrb),
    t("fluted-glass", "Fluted Glass", FlutedGlass),
    tp(
        "liquid-cross-reeded",
        "Liquid Glass: Cross Reeded",
        LiquidGlass,
        &LIQUID,
    ),
    tp(
        "liquid-hammered",
        "Liquid Glass: Hammered",
        LiquidGlass,
        &LIQUID_HAMMERED,
    ),
    tp(
        "liquid-diamond",
        "Liquid Glass: Diamond",
        LiquidGlass,
        &LIQUID_DIAMOND,
    ),
    tp(
        "liquid-hexagon",
        "Liquid Glass: Hexagon",
        LiquidGlass,
        &LIQUID_HEX,
    ),
    tp(
        "liquid-ripple",
        "Liquid Glass: Ripple",
        LiquidGlass,
        &LIQUID_RIPPLE,
    ),
    tp(
        "liquid-ice-crackle",
        "Liquid Glass: Ice Crackle",
        LiquidGlass,
        &LIQUID_CRACKLE,
    ),
    tp(
        "liquid-chevron",
        "Liquid Glass: Chevron Prism",
        LiquidGlass,
        &LIQUID_CHEVRON,
    ),
    tp(
        "liquid-seedy",
        "Liquid Glass: Seedy Bubbles",
        LiquidGlass,
        &LIQUID_SEEDY,
    ),
    tp(
        "liquid-pixel",
        "Liquid Glass: Glass Pixel",
        LiquidGlass,
        &LIQUID_PIXEL,
    ),
    tp(
        "liquid-jello",
        "Liquid Glass: Jello",
        LiquidGlass,
        &LIQUID_JELLO,
    ),
    // ---- Material and Texture (9) ----
    t("waves", "Waves", Waves),
    t("oil-paint", "Oil Paint", OilPaint),
    t("watercolor", "Watercolor", Watercolor),
    t("chrome", "Chrome", Chrome),
    t("thin-film", "Thin-Film", ThinFilm),
    t("marble", "Marble", Marble),
    t("molten", "Molten Metal", Molten),
    t("crystallize", "Crystallize", Crystallize),
    t("emboss", "Emboss", Emboss),
];

pub fn tile_by_id(id: &str) -> Option<&'static Tile> {
    TILES.iter().find(|t| t.id == id)
}

pub fn tiles_for_mode(mode: RenderMode) -> Vec<&'static Tile> {
    TILES.iter().filter(|t| t.mode == mode).collect()
}

pub fn tiles_in_category(cat: Category) -> Vec<&'static Tile> {
    TILES.iter().filter(|t| t.category() == cat).collect()
}

/// Search tiles by name, id, mode id or category label (case-insensitive).
pub fn search_tiles(query: &str) -> Vec<&'static Tile> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return TILES.iter().collect();
    }
    TILES
        .iter()
        .filter(|t| {
            t.name.to_lowercase().contains(&q)
                || t.id.contains(&q)
                || t.mode.id().to_lowercase().contains(&q)
                || t.category().label().to_lowercase().contains(&q)
                || t.mode.name().to_lowercase().contains(&q)
        })
        .collect()
}
