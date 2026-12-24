//! Preset catalogue: 171 generative presets, recipe encoding/decoding and the
//! user preset library.

pub mod generative;
pub mod library;
pub mod recipe;

pub use generative::{
    preset_by_id, presets_in_group, search as search_generative, validate_catalogue, GenGroup,
    GenPreset, StrengthBand, ASPECT_RATIOS, GEN_PRESETS, PROVIDERS, RESOLUTIONS,
};
pub use library::{Library, LibraryEntry};
pub use recipe::{Recipe, FILE_EXT as RECIPE_FILE_EXT, PREFIX as RECIPE_PREFIX};
