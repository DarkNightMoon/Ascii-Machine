//! Core vocabulary of the GLYPH engine.
//!
//! Everything else in the workspace builds on these types: the 91 render modes,
//! the 100 style tiles, the 17 tone ramps, the 15 dither algorithms and 15
//! palettes, the flat state model and the structured error type.

pub mod bitmap;
pub mod color;
pub mod crop;
pub mod dither;
pub mod error;
pub mod font;
pub mod mode;
pub mod palettes;
pub mod params;
pub mod ramps;
pub mod specs;
pub mod state;
pub mod tiles;

pub use bitmap::{Bitmap, Rgba};
pub use color::{
    clamp_u8, hex_to_rgb, hsl_to_rgb, hsv_to_rgb, lerp_rgb, luma, luma_u8, parse_color, rgb_to_hex,
    rgb_to_hsl, rgb_to_hsv,
};
pub use crop::Crop;
pub use dither::{DitherAlgo, DitherKind, DitherPalette, DITHER_ALGOS, DITHER_PALETTES};
pub use error::{codes, GlyphError, GlyphResult};
pub use mode::{Category, Family, RenderMode, Tier};
pub use params::{Control, ParamGroup, ParamSpec, Value};
pub use ramps::{RampGroup, RampPreset, RAMPS};
pub use state::{State, RECIPE_VERSION};
pub use tiles::{Tile, TILES};
