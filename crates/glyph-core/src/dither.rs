//! Dither engine tables: 15 algorithms (9 ordered, 2 noise, 4 error diffusion)
//! and 15 palettes with real colour definitions.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DitherKind {
    Ordered,
    Noise,
    Diffusion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DitherAlgo {
    Bayer2,
    Bayer4,
    Bayer8,
    Bayer16,
    Halftone,
    Radial,
    LinesH,
    LinesV,
    LinesD,
    WhiteNoise,
    BlueNoise,
    Floyd,
    Atkinson,
    Stucki,
    SierraLite,
}

impl DitherAlgo {
    pub const ALL: [DitherAlgo; 15] = [
        DitherAlgo::Bayer2,
        DitherAlgo::Bayer4,
        DitherAlgo::Bayer8,
        DitherAlgo::Bayer16,
        DitherAlgo::Halftone,
        DitherAlgo::Radial,
        DitherAlgo::LinesH,
        DitherAlgo::LinesV,
        DitherAlgo::LinesD,
        DitherAlgo::WhiteNoise,
        DitherAlgo::BlueNoise,
        DitherAlgo::Floyd,
        DitherAlgo::Atkinson,
        DitherAlgo::Stucki,
        DitherAlgo::SierraLite,
    ];

    pub fn id(self) -> &'static str {
        match self {
            DitherAlgo::Bayer2 => "bayer2",
            DitherAlgo::Bayer4 => "bayer4",
            DitherAlgo::Bayer8 => "bayer8",
            DitherAlgo::Bayer16 => "bayer16",
            DitherAlgo::Halftone => "halftone",
            DitherAlgo::Radial => "radial",
            DitherAlgo::LinesH => "linesH",
            DitherAlgo::LinesV => "linesV",
            DitherAlgo::LinesD => "linesD",
            DitherAlgo::WhiteNoise => "whiteNoise",
            DitherAlgo::BlueNoise => "blueNoise",
            DitherAlgo::Floyd => "floyd",
            DitherAlgo::Atkinson => "atkinson",
            DitherAlgo::Stucki => "stucki",
            DitherAlgo::SierraLite => "sierraLite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DitherAlgo::Bayer2 => "Bayer 2×2",
            DitherAlgo::Bayer4 => "Bayer 4×4",
            DitherAlgo::Bayer8 => "Bayer 8×8",
            DitherAlgo::Bayer16 => "Bayer 16×16",
            DitherAlgo::Halftone => "Halftone",
            DitherAlgo::Radial => "Radial",
            DitherAlgo::LinesH => "Lines H",
            DitherAlgo::LinesV => "Lines V",
            DitherAlgo::LinesD => "Lines D",
            DitherAlgo::WhiteNoise => "White noise",
            DitherAlgo::BlueNoise => "Blue noise",
            DitherAlgo::Floyd => "Floyd–Steinberg",
            DitherAlgo::Atkinson => "Atkinson",
            DitherAlgo::Stucki => "Stucki",
            DitherAlgo::SierraLite => "Sierra Lite",
        }
    }

    pub fn kind(self) -> DitherKind {
        match self {
            DitherAlgo::WhiteNoise | DitherAlgo::BlueNoise => DitherKind::Noise,
            DitherAlgo::Floyd
            | DitherAlgo::Atkinson
            | DitherAlgo::Stucki
            | DitherAlgo::SierraLite => DitherKind::Diffusion,
            _ => DitherKind::Ordered,
        }
    }

    pub fn from_id(id: &str) -> Option<DitherAlgo> {
        DitherAlgo::ALL.iter().copied().find(|a| a.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DitherPalette {
    Mono,
    Grey4,
    Grey8,
    Gameboy,
    Cga0,
    Cga1,
    Pico8,
    C64,
    Nes16,
    Rgb3,
    Cyberpunk,
    Pastel,
    Riso,
    Sepia,
    Original,
}

impl DitherPalette {
    pub const ALL: [DitherPalette; 15] = [
        DitherPalette::Mono,
        DitherPalette::Grey4,
        DitherPalette::Grey8,
        DitherPalette::Gameboy,
        DitherPalette::Cga0,
        DitherPalette::Cga1,
        DitherPalette::Pico8,
        DitherPalette::C64,
        DitherPalette::Nes16,
        DitherPalette::Rgb3,
        DitherPalette::Cyberpunk,
        DitherPalette::Pastel,
        DitherPalette::Riso,
        DitherPalette::Sepia,
        DitherPalette::Original,
    ];

    pub fn id(self) -> &'static str {
        match self {
            DitherPalette::Mono => "mono",
            DitherPalette::Grey4 => "grey4",
            DitherPalette::Grey8 => "grey8",
            DitherPalette::Gameboy => "gameboy",
            DitherPalette::Cga0 => "cga0",
            DitherPalette::Cga1 => "cga1",
            DitherPalette::Pico8 => "pico8",
            DitherPalette::C64 => "c64",
            DitherPalette::Nes16 => "nes16",
            DitherPalette::Rgb3 => "rgb3",
            DitherPalette::Cyberpunk => "cyberpunk",
            DitherPalette::Pastel => "pastel",
            DitherPalette::Riso => "riso",
            DitherPalette::Sepia => "sepia",
            DitherPalette::Original => "original",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DitherPalette::Mono => "Mono",
            DitherPalette::Grey4 => "4 Greys",
            DitherPalette::Grey8 => "8 Greys",
            DitherPalette::Gameboy => "Game Boy",
            DitherPalette::Cga0 => "CGA 0",
            DitherPalette::Cga1 => "CGA 1",
            DitherPalette::Pico8 => "PICO-8",
            DitherPalette::C64 => "Commodore 64",
            DitherPalette::Nes16 => "NES 16",
            DitherPalette::Rgb3 => "RGB 3-bit",
            DitherPalette::Cyberpunk => "Cyberpunk",
            DitherPalette::Pastel => "Pastel",
            DitherPalette::Riso => "Riso",
            DitherPalette::Sepia => "Sepia",
            DitherPalette::Original => "Original colour",
        }
    }

    /// Palette colours. `Original` has no fixed palette (returns empty).
    pub fn colors(self) -> &'static [[u8; 3]] {
        match self {
            DitherPalette::Mono => &MONO,
            DitherPalette::Grey4 => &GREY4,
            DitherPalette::Grey8 => &GREY8,
            DitherPalette::Gameboy => &GAMEBOY,
            DitherPalette::Cga0 => &CGA0,
            DitherPalette::Cga1 => &CGA1,
            DitherPalette::Pico8 => &PICO8,
            DitherPalette::C64 => &C64,
            DitherPalette::Nes16 => &NES16,
            DitherPalette::Rgb3 => &RGB3,
            DitherPalette::Cyberpunk => &CYBERPUNK,
            DitherPalette::Pastel => &PASTEL,
            DitherPalette::Riso => &RISO,
            DitherPalette::Sepia => &SEPIA,
            DitherPalette::Original => &[],
        }
    }

    pub fn from_id(id: &str) -> Option<DitherPalette> {
        DitherPalette::ALL.iter().copied().find(|p| p.id() == id)
    }
}

pub const DITHER_ALGOS: [DitherAlgo; 15] = DitherAlgo::ALL;
pub const DITHER_PALETTES: [DitherPalette; 15] = DitherPalette::ALL;

pub const MONO: [[u8; 3]; 2] = [[0, 0, 0], [255, 255, 255]];
pub const GREY4: [[u8; 3]; 4] = [[0, 0, 0], [85, 85, 85], [170, 170, 170], [255, 255, 255]];
pub const GREY8: [[u8; 3]; 8] = [
    [0, 0, 0],
    [36, 36, 36],
    [73, 73, 73],
    [109, 109, 109],
    [146, 146, 146],
    [182, 182, 182],
    [219, 219, 219],
    [255, 255, 255],
];
pub const GAMEBOY: [[u8; 3]; 4] = [[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]];
pub const CGA0: [[u8; 3]; 4] = [[0, 0, 0], [85, 255, 255], [255, 85, 255], [255, 255, 255]];
pub const CGA1: [[u8; 3]; 4] = [[0, 0, 0], [255, 85, 85], [85, 255, 85], [255, 255, 85]];
pub const PICO8: [[u8; 3]; 16] = [
    [0, 0, 0],
    [29, 43, 83],
    [126, 37, 83],
    [0, 135, 81],
    [171, 82, 54],
    [95, 87, 79],
    [194, 195, 199],
    [255, 241, 232],
    [255, 0, 77],
    [255, 163, 0],
    [255, 236, 39],
    [0, 228, 54],
    [41, 173, 255],
    [131, 118, 156],
    [255, 119, 168],
    [255, 204, 170],
];
pub const C64: [[u8; 3]; 16] = [
    [0, 0, 0],
    [255, 255, 255],
    [136, 0, 0],
    [170, 255, 238],
    [204, 68, 204],
    [0, 204, 85],
    [0, 0, 170],
    [238, 238, 119],
    [221, 136, 85],
    [102, 68, 0],
    [255, 119, 119],
    [51, 51, 51],
    [119, 119, 119],
    [170, 255, 102],
    [0, 136, 255],
    [187, 187, 187],
];
pub const NES16: [[u8; 3]; 16] = [
    [0, 0, 0],
    [252, 252, 252],
    [188, 188, 188],
    [124, 124, 124],
    [176, 16, 0],
    [228, 92, 16],
    [248, 184, 0],
    [0, 168, 0],
    [0, 120, 248],
    [0, 88, 248],
    [104, 68, 252],
    [216, 0, 204],
    [248, 56, 0],
    [248, 120, 88],
    [252, 224, 168],
    [60, 188, 252],
];
pub const RGB3: [[u8; 3]; 8] = [
    [0, 0, 0],
    [0, 0, 255],
    [0, 255, 0],
    [0, 255, 255],
    [255, 0, 0],
    [255, 0, 255],
    [255, 255, 0],
    [255, 255, 255],
];
pub const CYBERPUNK: [[u8; 3]; 8] = [
    [13, 2, 33],
    [40, 9, 87],
    [114, 28, 214],
    [255, 42, 109],
    [255, 213, 0],
    [0, 240, 255],
    [0, 180, 140],
    [245, 245, 255],
];
pub const PASTEL: [[u8; 3]; 8] = [
    [255, 250, 240],
    [255, 209, 220],
    [255, 228, 181],
    [200, 240, 200],
    [173, 216, 230],
    [214, 205, 255],
    [255, 200, 170],
    [120, 120, 140],
];
pub const RISO: [[u8; 3]; 6] = [
    [0, 0, 0],
    [255, 72, 176],
    [0, 120, 191],
    [255, 232, 0],
    [0, 169, 92],
    [249, 236, 225],
];
pub const SEPIA: [[u8; 3]; 6] = [
    [31, 20, 12],
    [76, 53, 35],
    [128, 95, 62],
    [176, 141, 99],
    [221, 192, 152],
    [245, 233, 212],
];
