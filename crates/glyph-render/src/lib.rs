//! GLYPH rendering engine.
//!
//! The CPU reference renderer (`render_style`) implements every one of the 91
//! render modes in pure Rust and is what the tests, golden renders and export
//! path verify pixel-for-pixel. `gpu` holds the wgpu/WGSL pipeline used for
//! interactive presentation and the real-time post effects.

pub mod distort;
pub mod geometric;
pub mod glass;
pub mod glitch;
pub mod glyphs;
pub mod gpu;
pub mod helpers;
pub mod light;
pub mod material;
pub mod pipeline;
pub mod pixel;
pub mod print;

use glyph_core::{Bitmap, RenderMode, State};

/// Per-glyph effect parameters extracted from the post stack.
#[derive(Clone, Copy, Debug)]
pub struct CharBloom {
    pub threshold: f32,
    pub radius: f32,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CharChroma {
    pub offset: f32,
    pub angle: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CharFxParams {
    pub bloom: Option<CharBloom>,
    pub chroma: Option<CharChroma>,
}

impl CharFxParams {
    pub fn from_post(post: &glyph_effects::PostFx) -> Self {
        let mut out = CharFxParams::default();
        if post.is_on("charBloom") {
            out.bloom = Some(CharBloom {
                threshold: post.f32("charBloom", "threshold") / 100.0,
                radius: post.f32("charBloom", "radius"),
                intensity: post.f32("charBloom", "intensity") / 100.0,
            });
        }
        if post.is_on("charChroma") {
            out.chroma = Some(CharChroma {
                offset: post.f32("charChroma", "offset"),
                angle: post.f32("charChroma", "angle"),
            });
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    pub frame: u64,
    pub time: f64,
    /// When true the mode animates (still export at time 0, video frames at t).
    pub animate: bool,
    /// Whether Pro modes are permitted on the current tier.
    pub allow_pro: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            frame: 0,
            time: 0.0,
            animate: false,
            allow_pro: true,
        }
    }
}

impl RenderOptions {
    /// Options for frame `i` of an animated export at `fps`.
    pub fn at_frame(i: u64, fps: f64) -> Self {
        Self {
            frame: i,
            time: i as f64 / fps.max(1.0),
            animate: true,
            allow_pro: true,
        }
    }
}

/// Per-render context passed to every style implementation.
#[derive(Clone, Copy, Debug)]
pub struct RCtx {
    pub w: i32,
    pub h: i32,
    pub frame: u64,
    pub time: f64,
    pub animate: bool,
    pub seed: u32,
    pub char_fx: CharFxParams,
}

impl RCtx {
    pub fn new(src: &Bitmap, opts: RenderOptions, char_fx: CharFxParams) -> Self {
        let t = if opts.animate { opts.time } else { 0.0 };
        Self {
            w: src.width as i32,
            h: src.height as i32,
            frame: if opts.animate { opts.frame } else { 0 },
            time: t,
            animate: opts.animate,
            seed: 1,
            char_fx,
        }
    }

    /// Adaptive radius scale relative to a 1080p reference frame.
    #[inline]
    pub fn scale(&self) -> f32 {
        let min_dim = self.w.min(self.h) as f32;
        (min_dim / 1080.0).clamp(0.25, 4.0)
    }

    /// Scale a reference-space pixel value to this canvas.
    #[inline]
    pub fn px(&self, v: f32) -> f32 {
        v * self.scale()
    }

    /// Animation phase for the current time at `speed` cycles per second.
    #[inline]
    pub fn phase(&self, speed: f32) -> f32 {
        if self.animate {
            self.time as f32 * speed * std::f32::consts::TAU
        } else {
            0.0
        }
    }

    /// Normalised frame time (seconds, 0 when still).
    #[inline]
    pub fn t(&self) -> f32 {
        if self.animate {
            self.time as f32
        } else {
            0.0
        }
    }
}

/// Dispatch to the implementation of `state.mode`. Does not check the tier;
/// `pipeline::render` does that.
pub fn render_style(
    src: &Bitmap,
    state: &State,
    opts: RenderOptions,
    char_fx: CharFxParams,
) -> Bitmap {
    let ctx = RCtx::new(src, opts, char_fx);
    use RenderMode::*;
    match state.mode {
        // ASCII and Text
        Characters => glyphs::characters(src, state, &ctx),
        AsciiStudio => glyphs::ascii_studio(src, state, &ctx),
        BlockChars => glyphs::block_chars(src, state, &ctx),
        Dots => glyphs::dots(src, state, &ctx),
        Mixed => glyphs::mixed(src, state, &ctx),
        Braille => glyphs::braille(src, state, &ctx),
        // Pixel and Blocks
        Pixel => pixel::pixel(src, state, &ctx),
        Mosaic => pixel::mosaic(src, state, &ctx),
        Lego => pixel::lego(src, state, &ctx),
        Voxel => pixel::voxel(src, state, &ctx),
        HexMosaic => pixel::hex_mosaic(src, state, &ctx),
        LedMatrix => pixel::led_matrix(src, state, &ctx),
        // Print and Paper
        Dither => print::dither(src, state, &ctx),
        Stippling => print::stippling(src, state, &ctx),
        Risograph => print::risograph(src, state, &ctx),
        Comic => print::comic(src, state, &ctx),
        Sketch => print::sketch(src, state, &ctx),
        Engraving => print::engraving(src, state, &ctx),
        Warhol => print::warhol(src, state, &ctx),
        Blueprint => print::blueprint(src, state, &ctx),
        Halftone => print::halftone(src, state, &ctx),
        Ukiyoe => print::ukiyoe(src, state, &ctx),
        Posterize => print::posterize(src, state, &ctx),
        Mezzotint => print::mezzotint(src, state, &ctx),
        Pointillize => print::pointillize(src, state, &ctx),
        Crosshatch => print::crosshatch(src, state, &ctx),
        HalftoneCmyk => print::halftone_cmyk(src, state, &ctx),
        // Geometric
        Cross => geometric::cross(src, state, &ctx),
        Diamond => geometric::diamond(src, state, &ctx),
        Lines => geometric::lines(src, state, &ctx),
        Diagonal => geometric::diagonal(src, state, &ctx),
        Specimen => geometric::specimen(src, state, &ctx),
        LowPoly => geometric::low_poly(src, state, &ctx),
        Droste => geometric::droste(src, state, &ctx),
        Truchet => geometric::truchet(src, state, &ctx),
        IsoExtrude => geometric::iso_extrude(src, state, &ctx),
        FlowField => geometric::flow_field(src, state, &ctx),
        Lattice => geometric::lattice(src, state, &ctx),
        Topography => geometric::topography(src, state, &ctx),
        Forms => geometric::forms(src, state, &ctx),
        Schematic => geometric::schematic(src, state, &ctx),
        NeonGrid => geometric::neon_grid(src, state, &ctx),
        // Distort
        Smudge => distort::smudge(src, state, &ctx),
        Pinch => distort::pinch(src, state, &ctx),
        Spherize => distort::spherize(src, state, &ctx),
        Twirl => distort::twirl(src, state, &ctx),
        Ripple => distort::zigzag_saw(src, state, &ctx),
        Zigzag => distort::ripple_rings(src, state, &ctx),
        Polar => distort::polar(src, state, &ctx),
        Shear => distort::shear(src, state, &ctx),
        // Blur and Focus
        MotionBlur => distort::motion_blur(src, state, &ctx),
        TiltShift => distort::tilt_shift(src, state, &ctx),
        GaussianBlur => distort::gaussian_blur(src, state, &ctx),
        RadialBlur => distort::radial_blur(src, state, &ctx),
        // Glitch and Signal
        Crt => glitch::crt(src, state, &ctx),
        PixelSort => glitch::pixel_sort(src, state, &ctx),
        Forensics => glitch::forensics(src, state, &ctx),
        Glitch => glitch::glitch(src, state, &ctx),
        Datamosh => glitch::datamosh(src, state, &ctx),
        Lofi => glitch::lofi(src, state, &ctx),
        RgbSplit => glitch::rgb_split(src, state, &ctx),
        Scanline => glitch::scanline(src, state, &ctx),
        Thermal => glitch::thermal(src, state, &ctx),
        Beacon => glitch::beacon(src, state, &ctx),
        // Light and Colour
        Disco => light::disco(src, state, &ctx),
        Anaglyph => light::anaglyph(src, state, &ctx),
        GradientMap => light::gradient_map(src, state, &ctx),
        Prism => light::prism(src, state, &ctx),
        Dreamdust => light::dreamdust(src, state, &ctx),
        LightWind => light::light_wind(src, state, &ctx),
        Starburst => light::starburst(src, state, &ctx),
        Warpbloom => light::warpbloom(src, state, &ctx),
        Duotone => light::duotone(src, state, &ctx),
        EdgeGlow => light::edge_glow(src, state, &ctx),
        Lens => light::lens(src, state, &ctx),
        // Glass
        FrostedGlass => glass::frosted_glass(src, state, &ctx),
        StainedGlass => glass::stained_glass(src, state, &ctx),
        Shatter => glass::shatter(src, state, &ctx),
        Vitrine => glass::vitrine(src, state, &ctx),
        GlassOrb => glass::glass_orb(src, state, &ctx),
        FlutedGlass => glass::fluted_glass(src, state, &ctx),
        LiquidGlass => glass::liquid_glass(src, state, &ctx),
        // Material and Texture
        Waves => material::waves(src, state, &ctx),
        OilPaint => material::oil_paint(src, state, &ctx),
        Watercolor => material::watercolor(src, state, &ctx),
        Chrome => material::chrome(src, state, &ctx),
        ThinFilm => material::thin_film(src, state, &ctx),
        Marble => material::marble(src, state, &ctx),
        Molten => material::molten(src, state, &ctx),
        Crystallize => material::crystallize(src, state, &ctx),
        Emboss => material::emboss(src, state, &ctx),
    }
}
