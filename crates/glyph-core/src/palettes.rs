//! Named colour palettes used by `colorMode: "palette"` and by the palette
//! driven styles (print, tiles, neon grid, molten, duotone).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StylePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub colors: &'static [[u8; 3]],
}

pub const STYLE_PALETTES: &[StylePalette] = &[
    StylePalette {
        id: "mono",
        name: "Mono",
        colors: &MONO,
    },
    StylePalette {
        id: "ink",
        name: "Ink on Paper",
        colors: &INK_PAPER,
    },
    StylePalette {
        id: "amber",
        name: "Amber CRT",
        colors: &AMBER,
    },
    StylePalette {
        id: "green-crt",
        name: "Green CRT",
        colors: &GREEN_CRT,
    },
    StylePalette {
        id: "gameboy",
        name: "Game Boy",
        colors: &crate::dither::GAMEBOY,
    },
    StylePalette {
        id: "pico8",
        name: "PICO-8",
        colors: &crate::dither::PICO8,
    },
    StylePalette {
        id: "c64",
        name: "Commodore 64",
        colors: &crate::dither::C64,
    },
    StylePalette {
        id: "nes",
        name: "NES",
        colors: &crate::dither::NES16,
    },
    StylePalette {
        id: "riso",
        name: "Riso",
        colors: &crate::dither::RISO,
    },
    StylePalette {
        id: "cyberpunk",
        name: "Cyberpunk",
        colors: &crate::dither::CYBERPUNK,
    },
    StylePalette {
        id: "pastel",
        name: "Pastel",
        colors: &crate::dither::PASTEL,
    },
    StylePalette {
        id: "sepia",
        name: "Sepia",
        colors: &crate::dither::SEPIA,
    },
    StylePalette {
        id: "thermal",
        name: "Thermal",
        colors: &THERMAL,
    },
    StylePalette {
        id: "neon",
        name: "Neon",
        colors: &NEON,
    },
    StylePalette {
        id: "vapourwave",
        name: "Vapourwave",
        colors: &VAPOURWAVE,
    },
    StylePalette {
        id: "sunset",
        name: "Sunset",
        colors: &SUNSET,
    },
    StylePalette {
        id: "forest",
        name: "Forest",
        colors: &FOREST,
    },
    StylePalette {
        id: "ocean",
        name: "Ocean",
        colors: &OCEAN,
    },
    StylePalette {
        id: "pop",
        name: "Pop Art",
        colors: &POP,
    },
    StylePalette {
        id: "blueprint",
        name: "Blueprint",
        colors: &BLUEPRINT,
    },
    StylePalette {
        id: "chromatic",
        name: "Chromatic",
        colors: &CHROMATIC,
    },
];

pub const MONO: [[u8; 3]; 3] = [[0, 0, 0], [128, 128, 128], [255, 255, 255]];
pub const INK_PAPER: [[u8; 3]; 3] = [[17, 17, 17], [80, 72, 62], [244, 241, 232]];
pub const AMBER: [[u8; 3]; 4] = [[20, 8, 0], [120, 52, 0], [255, 150, 0], [255, 220, 140]];
pub const GREEN_CRT: [[u8; 3]; 4] = [[0, 14, 0], [0, 80, 20], [40, 220, 80], [190, 255, 190]];
pub const THERMAL: [[u8; 3]; 8] = [
    [0, 0, 20],
    [20, 20, 130],
    [110, 0, 160],
    [200, 20, 100],
    [240, 80, 20],
    [255, 170, 0],
    [255, 240, 100],
    [255, 255, 255],
];
pub const NEON: [[u8; 3]; 5] = [
    [10, 4, 24],
    [255, 0, 128],
    [0, 240, 255],
    [255, 240, 0],
    [255, 255, 255],
];
pub const VAPOURWAVE: [[u8; 3]; 6] = [
    [26, 12, 56],
    [92, 40, 150],
    [255, 80, 170],
    [255, 140, 200],
    [80, 220, 255],
    [255, 250, 180],
];
pub const SUNSET: [[u8; 3]; 6] = [
    [24, 10, 44],
    [92, 28, 92],
    [214, 64, 86],
    [255, 128, 70],
    [255, 200, 110],
    [255, 244, 214],
];
pub const FOREST: [[u8; 3]; 5] = [
    [8, 18, 12],
    [24, 60, 40],
    [58, 110, 62],
    [140, 170, 90],
    [226, 232, 190],
];
pub const OCEAN: [[u8; 3]; 5] = [
    [4, 14, 34],
    [10, 52, 96],
    [20, 110, 160],
    [90, 190, 210],
    [220, 245, 250],
];
pub const POP: [[u8; 3]; 5] = [
    [0, 0, 0],
    [255, 0, 90],
    [255, 230, 0],
    [0, 170, 255],
    [255, 255, 255],
];
pub const BLUEPRINT: [[u8; 3]; 4] = [[6, 26, 72], [20, 66, 150], [140, 190, 255], [240, 248, 255]];
pub const CHROMATIC: [[u8; 3]; 8] = [
    [5, 5, 10],
    [230, 30, 40],
    [245, 130, 20],
    [245, 220, 40],
    [50, 190, 80],
    [30, 140, 230],
    [110, 60, 220],
    [250, 250, 255],
];

pub fn palette_by_id(id: &str) -> Option<&'static StylePalette> {
    STYLE_PALETTES.iter().find(|p| p.id == id)
}

/// Nearest palette colour by weighted RGB distance.
pub fn nearest_color(palette: &[[u8; 3]], c: [u8; 3]) -> [u8; 3] {
    if palette.is_empty() {
        return c;
    }
    let mut best = palette[0];
    let mut best_d = f32::MAX;
    for p in palette {
        let dr = p[0] as f32 - c[0] as f32;
        let dg = p[1] as f32 - c[1] as f32;
        let db = p[2] as f32 - c[2] as f32;
        // Redmean-ish weighting approximates perceptual distance cheaply.
        let d = 2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db;
        if d < best_d {
            best_d = d;
            best = *p;
        }
    }
    best
}

/// Sample a multi-stop palette at t in 0..1.
pub fn sample_gradient(colors: &[[u8; 3]], t: f32) -> [u8; 3] {
    if colors.is_empty() {
        return [0, 0, 0];
    }
    if colors.len() == 1 {
        return colors[0];
    }
    let t = t.clamp(0.0, 1.0) * (colors.len() - 1) as f32;
    let i = (t.floor() as usize).min(colors.len() - 2);
    let f = t - i as f32;
    let a = colors[i];
    let b = colors[i + 1];
    [
        crate::color::clamp_u8(a[0] as f32 + (b[0] as f32 - a[0] as f32) * f),
        crate::color::clamp_u8(a[1] as f32 + (b[1] as f32 - a[1] as f32) * f),
        crate::color::clamp_u8(a[2] as f32 + (b[2] as f32 - a[2] as f32) * f),
    ]
}
