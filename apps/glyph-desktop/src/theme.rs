//! Design tokens for the GLYPH desktop shell. Every view reads colours,
//! spacing and radii from here so dark and light themes stay consistent.

use gpui::Rgba;

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub window_bg: u32,
    pub panel_bg: u32,
    pub panel_alt: u32,
    pub raised_bg: u32,
    pub input_bg: u32,
    pub hover_bg: u32,
    pub border: u32,
    pub border_strong: u32,
    pub text: u32,
    pub text_muted: u32,
    pub text_faint: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_text: u32,
    pub accent_soft: u32,
    pub danger: u32,
    pub success: u32,
    pub warning: u32,
    pub canvas_bg: u32,
    pub overlay: u32,
}

impl Theme {
    pub const DARK: Theme = Theme {
        name: "dark",
        window_bg: 0x0d0f13,
        panel_bg: 0x14171d,
        panel_alt: 0x191d25,
        raised_bg: 0x1f242e,
        input_bg: 0x0f1217,
        hover_bg: 0x232935,
        border: 0x262c38,
        border_strong: 0x3a4354,
        text: 0xe8ecf2,
        text_muted: 0x9aa4b5,
        text_faint: 0x626d80,
        accent: 0x53b9ff,
        accent_hover: 0x7bccff,
        accent_text: 0x06131f,
        accent_soft: 0x16344b,
        danger: 0xff6b6b,
        success: 0x58d68d,
        warning: 0xffb454,
        canvas_bg: 0x0a0c10,
        overlay: 0x08090c,
    };

    pub const LIGHT: Theme = Theme {
        name: "light",
        window_bg: 0xefede8,
        panel_bg: 0xfaf9f6,
        panel_alt: 0xf2f0eb,
        raised_bg: 0xffffff,
        input_bg: 0xffffff,
        hover_bg: 0xe9e6df,
        border: 0xd8d3c9,
        border_strong: 0xb9b3a7,
        text: 0x1b1d21,
        text_muted: 0x5d6470,
        text_faint: 0x8c93a0,
        accent: 0x0a6fd6,
        accent_hover: 0x0b5fb6,
        accent_text: 0xffffff,
        accent_soft: 0xd8e9fb,
        danger: 0xc93434,
        success: 0x1c7a45,
        warning: 0xb06308,
        canvas_bg: 0xe4e1da,
        overlay: 0x9a968e,
    };

    pub fn for_dark(dark: bool) -> Theme {
        if dark {
            Theme::DARK
        } else {
            Theme::LIGHT
        }
    }
}

#[inline]
pub fn c(hex: u32) -> Rgba {
    gpui::rgb(hex)
}

#[inline]
pub fn ca(hex: u32, alpha: u8) -> Rgba {
    gpui::rgba((hex << 8) | alpha as u32)
}

pub mod space {
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
}

pub mod radius {
    pub const SM: f32 = 4.0;
    pub const MD: f32 = 6.0;
    pub const LG: f32 = 10.0;
    pub const PILL: f32 = 999.0;
}

pub mod text_size {
    pub const XS: f32 = 10.0;
    pub const SM: f32 = 11.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 14.0;
    pub const XL: f32 = 18.0;
}
