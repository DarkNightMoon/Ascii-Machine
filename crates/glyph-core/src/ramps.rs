//! 17 tone-ramp presets in four groups. Ramps run dark to light: the first
//! character is used for the darkest cell and the last for the brightest.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RampGroup {
    Classic,
    Blocks,
    Coded,
    Glyphs,
}

impl RampGroup {
    pub fn label(self) -> &'static str {
        match self {
            RampGroup::Classic => "Classic",
            RampGroup::Blocks => "Blocks",
            RampGroup::Coded => "Coded",
            RampGroup::Glyphs => "Glyphs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RampPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub group: RampGroup,
    pub chars: &'static str,
    /// Forensics uses a bitmap stamp path (2x2 block stamps) rather than glyphs.
    pub bitmap_stamp: bool,
}

pub const RAMP_STANDARD: &str = "@#S08Xx+=-;:. ";
pub const RAMP_FORENSIC_CHARS: &str = "▖▄█ ";

pub const RAMPS: &[RampPreset] = &[
    RampPreset {
        id: "standard",
        name: "Standard",
        group: RampGroup::Classic,
        chars: "@#S08Xx+=-;:. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "classic",
        name: "Classic ASCII",
        group: RampGroup::Classic,
        chars: "@%#*+=-:. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "ink",
        name: "Ink",
        group: RampGroup::Classic,
        chars: "@&$%#?*+~:. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "minimal",
        name: "Minimal",
        group: RampGroup::Classic,
        chars: "█▄▀ ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "forensic",
        name: "Forensic",
        group: RampGroup::Classic,
        chars: RAMP_FORENSIC_CHARS,
        bitmap_stamp: true,
    },
    RampPreset {
        id: "blocks-4",
        name: "Shade Blocks",
        group: RampGroup::Blocks,
        chars: "█▓▒░ ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "blocks-8",
        name: "Eight Blocks",
        group: RampGroup::Blocks,
        chars: "█▇▆▅▄▃▂▁ ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "blocks-10",
        name: "Ten Blocks",
        group: RampGroup::Blocks,
        chars: "█▛▙▟▜▚▞▘▝ ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "braille-ramp",
        name: "Braille Brushes",
        group: RampGroup::Blocks,
        chars: "⣿⣷⣦⣤⣠⣄⡄⠆⠄⠂ ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "coded-digits",
        name: "Digits",
        group: RampGroup::Coded,
        chars: "8069453271. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "coded-bin",
        name: "Binary",
        group: RampGroup::Coded,
        chars: "10 ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "coded-mixed",
        name: "Mixed Code",
        group: RampGroup::Coded,
        chars: "@#10Xx*+-. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "coded-dna",
        name: "Sequence",
        group: RampGroup::Coded,
        chars: "WMBHAXKOQwvcr:. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "glyph-moon",
        name: "Moon Phases",
        group: RampGroup::Glyphs,
        chars: "●◕◑◔○∙·. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "glyph-shapes",
        name: "Shapes",
        group: RampGroup::Glyphs,
        chars: "█◆◼▲▼◇△▽·. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "glyph-symbols",
        name: "Symbols",
        group: RampGroup::Glyphs,
        chars: "#ΣΔΨΩ×÷+·. ",
        bitmap_stamp: false,
    },
    RampPreset {
        id: "glyph-halfwidth",
        name: "Halfwidth",
        group: RampGroup::Glyphs,
        chars: "ﾊﾐﾋﾂｳｼﾅﾓﾆｻﾜｵﾘｱﾎﾃﾏｹﾒｰ･ ",
        bitmap_stamp: false,
    },
];

pub fn ramp_by_id(id: &str) -> Option<&'static RampPreset> {
    RAMPS.iter().find(|r| r.id == id)
}

pub fn ramp_by_chars(chars: &str) -> Option<&'static RampPreset> {
    RAMPS.iter().find(|r| r.chars == chars)
}

pub fn ramps_in_group(group: RampGroup) -> Vec<&'static RampPreset> {
    RAMPS.iter().filter(|r| r.group == group).collect()
}

/// True when the character set is the documented Forensic ramp (or the bare
/// Forensic marker used by recipes), which selects the bitmap stamp path.
pub fn is_forensic_ramp(chars: &str) -> bool {
    chars == RAMP_FORENSIC_CHARS || chars.eq_ignore_ascii_case("forensic")
}

/// Index into `chars` for a luminance value 0..1. Runs darkest → brightest.
#[inline]
pub fn ramp_index(chars: &str, luma01: f32) -> usize {
    let count = chars.chars().count();
    if count == 0 {
        return 0;
    }
    let l = luma01.clamp(0.0, 1.0);
    let idx = (l * count as f32).floor() as usize;
    idx.min(count - 1)
}

#[inline]
pub fn ramp_char(chars: &str, luma01: f32) -> char {
    let idx = ramp_index(chars, luma01);
    chars.chars().nth(idx).unwrap_or(' ')
}
