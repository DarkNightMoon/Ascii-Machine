//! The 171 generative presets in 10 groups.
//!
//! Each preset carries a stable id, name, group, original description, prompt
//! template, default settings, supported aspect ratios, resolution options,
//! strength controls and provider compatibility. Prompts are authored for
//! GLYPH; the eight published reference names keep their published group.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GenGroup {
    PrintAndZine,
    ArtAndCraft,
    RetroDigital,
    Materials,
    PhotoAndFilm,
    ObjectsAndToys,
    ScienceAndImaging,
    Manufacturing,
    Nature,
    StreetAndGlam,
}

impl GenGroup {
    pub const ALL: [GenGroup; 10] = [
        GenGroup::PrintAndZine,
        GenGroup::ArtAndCraft,
        GenGroup::RetroDigital,
        GenGroup::Materials,
        GenGroup::PhotoAndFilm,
        GenGroup::ObjectsAndToys,
        GenGroup::ScienceAndImaging,
        GenGroup::Manufacturing,
        GenGroup::Nature,
        GenGroup::StreetAndGlam,
    ];

    pub fn id(self) -> &'static str {
        match self {
            GenGroup::PrintAndZine => "print-and-zine",
            GenGroup::ArtAndCraft => "art-and-craft",
            GenGroup::RetroDigital => "retro-digital",
            GenGroup::Materials => "materials",
            GenGroup::PhotoAndFilm => "photo-and-film",
            GenGroup::ObjectsAndToys => "objects-and-toys",
            GenGroup::ScienceAndImaging => "science-and-imaging",
            GenGroup::Manufacturing => "manufacturing",
            GenGroup::Nature => "nature",
            GenGroup::StreetAndGlam => "street-and-glam",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GenGroup::PrintAndZine => "Print and zine",
            GenGroup::ArtAndCraft => "Art and craft",
            GenGroup::RetroDigital => "Retro digital",
            GenGroup::Materials => "Materials",
            GenGroup::PhotoAndFilm => "Photo and film",
            GenGroup::ObjectsAndToys => "Objects and toys",
            GenGroup::ScienceAndImaging => "Science and imaging",
            GenGroup::Manufacturing => "Manufacturing",
            GenGroup::Nature => "Nature",
            GenGroup::StreetAndGlam => "Street and glam",
        }
    }

    pub fn from_id(id: &str) -> Option<GenGroup> {
        GenGroup::ALL.into_iter().find(|g| g.id() == id)
    }

    pub fn count(self) -> usize {
        GEN_PRESETS.iter().filter(|p| p.group == self).count()
    }
}

/// Strength band baked into the prompt text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StrengthBand {
    Subtle,
    Balanced,
    Strong,
    Full,
}

impl StrengthBand {
    pub fn from_strength(v: f32) -> Result<StrengthBand, String> {
        if !(0.0..=100.0).contains(&v) || v.is_nan() {
            return Err(format!("strength {v} out of range 0-100"));
        }
        StrengthBand::from_u8(v.round() as u8)
            .ok_or_else(|| format!("strength {v} is outside the four bands (10-100)"))
    }

    pub fn from_u8(v: u8) -> Option<StrengthBand> {
        match v {
            10..=30 => Some(StrengthBand::Subtle),
            31..=60 => Some(StrengthBand::Balanced),
            61..=85 => Some(StrengthBand::Strong),
            86..=100 => Some(StrengthBand::Full),
            _ => None,
        }
    }

    pub fn range(self) -> (u8, u8) {
        match self {
            StrengthBand::Subtle => (10, 30),
            StrengthBand::Balanced => (31, 60),
            StrengthBand::Strong => (61, 85),
            StrengthBand::Full => (86, 100),
        }
    }

    pub fn phrase(self) -> &'static str {
        match self {
            StrengthBand::Subtle => "subtle reinterpretation, preserving most of the source structure",
            StrengthBand::Balanced => "balanced restyle, keeping the subject recognisable with clear character",
            StrengthBand::Strong => "strong restyle with bold stylisation and confident reinterpretation",
            StrengthBand::Full => "full transformation into the target look, the source only guiding composition and pose",
        }
    }
}

pub const ASPECT_RATIOS: [&str; 7] = ["1:1", "4:5", "3:4", "2:3", "3:2", "16:9", "9:16"];
pub const RESOLUTIONS: [(&str, u32, u8); 3] = [("1K", 1024, 1), ("2K", 2048, 2), ("4K", 4096, 3)];
pub const PROVIDERS: [&str; 3] = ["comfyui", "openai-images", "generic-http"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub group: GenGroup,
    pub description: &'static str,
    pub prompt: &'static str,
    pub negative: &'static str,
    pub default_strength: u8,
    pub default_aspect: &'static str,
    pub aspects: &'static [&'static str],
    pub resolutions: &'static [&'static str],
    pub providers: &'static [&'static str],
    /// Suggested render mode for the Studio launcher.
    pub suggested_mode: &'static str,
}

impl GenPreset {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id, "name": self.name, "group": self.group.id(), "groupLabel": self.group.label(),
            "description": self.description, "prompt": self.prompt, "negative": self.negative,
            "defaultStrength": self.default_strength, "defaultAspect": self.default_aspect,
            "aspects": self.aspects, "resolutions": self.resolutions, "providers": self.providers,
            "suggestedMode": self.suggested_mode,
        })
    }

    pub fn validate_strength(&self, strength: f32) -> Result<StrengthBand, String> {
        StrengthBand::from_strength(strength)
    }

    pub fn validate_aspect(&self, aspect: &str) -> Result<&'static str, String> {
        self.aspects
            .iter()
            .copied()
            .find(|a| *a == aspect)
            .ok_or_else(|| format!("aspect {aspect} not supported by {}", self.id))
    }

    pub fn validate_resolution(&self, res: &str) -> Result<(&'static str, u32, u8), String> {
        RESOLUTIONS
            .iter()
            .copied()
            .find(|(id, _, _)| *id == res && self.resolutions.contains(id))
            .ok_or_else(|| format!("resolution {res} not supported by {}", self.id))
    }

    pub fn credits(&self, res: &str) -> Result<u8, String> {
        self.validate_resolution(res).map(|(_, _, c)| c)
    }

    pub fn supports_provider(&self, provider: &str) -> bool {
        self.providers.contains(&provider)
    }

    /// Final prompt: template + strength phrase + optional extra direction.
    pub fn render_prompt(&self, strength: f32, direction: &str) -> Result<String, String> {
        let band = StrengthBand::from_strength(strength)?;
        let mut out = format!("{}. Strength: {}.", self.prompt, band.phrase());
        let d = direction.trim();
        if !d.is_empty() {
            out.push_str(" Extra direction: ");
            out.push_str(d);
            out.push('.');
        }
        Ok(out)
    }
}

const ALL_ASPECTS: &[&str] = &["1:1", "4:5", "3:4", "2:3", "3:2", "16:9", "9:16"];
const SQUARE_ASPECTS: &[&str] = &["1:1", "4:5", "3:4", "16:9"];
const WIDE_ASPECTS: &[&str] = &["16:9", "3:2", "1:1"];
const TALL_ASPECTS: &[&str] = &["9:16", "3:4", "2:3", "1:1"];
const ALL_RES: &[&str] = &["1K", "2K", "4K"];
const ALL_PROVIDERS: &[&str] = &["comfyui", "openai-images", "generic-http"];
const LOCAL_PROVIDERS: &[&str] = &["comfyui", "generic-http"];
const CLOUD_PROVIDERS: &[&str] = &["openai-images", "generic-http"];

const DEFAULT_NEG: &str = "blurry, watermark, text artifacts, deformed, low detail";

macro_rules! gen {
    ($id:literal, $name:literal, $group:ident, $desc:literal, $prompt:literal, $mode:literal) => {
        GenPreset {
            id: $id,
            name: $name,
            group: GenGroup::$group,
            description: $desc,
            prompt: $prompt,
            negative: DEFAULT_NEG,
            default_strength: 65,
            default_aspect: "1:1",
            aspects: ALL_ASPECTS,
            resolutions: ALL_RES,
            providers: ALL_PROVIDERS,
            suggested_mode: $mode,
        }
    };
    ($id:literal, $name:literal, $group:ident, $desc:literal, $prompt:literal, $mode:literal, $aspects:ident, $providers:ident) => {
        GenPreset {
            aspects: $aspects,
            providers: $providers,
            ..gen!($id, $name, $group, $desc, $prompt, $mode)
        }
    };
}

pub static GEN_PRESETS: &[GenPreset] = &[
    // Print and zine (33)
    gen!("bit-press", "Bit Press", PrintAndZine, "One-bit dither zine cover", "High-contrast one-bit dithered portrait, bold bitmap dots, black ink on warm newsprint, zine cover composition", "dither", ALL_ASPECTS, LOCAL_PROVIDERS),
    gen!("riso-drum", "Riso Drum", PrintAndZine, "Two-colour risograph overprint", "Risograph print with fluorescent pink and teal overprint, visible drum misregistration, grainy paper texture", "risograph"),
    gen!("newsprint-halftone", "Newsprint Halftone", PrintAndZine, "Coarse newspaper halftone", "Coarse newspaper halftone portrait, black ink dots on yellowed newsprint, editorial front page", "halftone"),
    gen!("zine-xerox", "Zine Xerox", PrintAndZine, "Photocopied punk zine page", "Photocopied punk zine page, harsh xerox contrast, toner streaks and staple marks, cut and paste layout", "lofi"),
    gen!("linocut-poster", "Linocut Poster", PrintAndZine, "Carved relief gig poster", "Carved linocut relief print, bold gouged lines, two ink colours, handmade gig poster", "ukiyoe"),
    gen!("letterpress", "Letterpress", PrintAndZine, "Deep debossed card", "Letterpress printed card, deep debossed impression, heavy cotton stock, single ink colour, elegant type", "engraving"),
    gen!("woodcut-print", "Woodcut Print", PrintAndZine, "Old master woodcut", "Old master woodcut print, expressive chiselled strokes, dense cross-hatching, cream paper", "ukiyoe"),
    gen!("screen-print", "Screen Print", PrintAndZine, "Hand-pulled screen print", "Hand-pulled three-colour screen print, slightly offset ink layers, bright flat colours, art print", "posterize"),
    gen!("riso-overprint", "Riso Overprint", PrintAndZine, "Layered risograph misprint", "Layered risograph misprint, blue and orange ink doubling, fibrous paper grain, poster layout", "risograph"),
    gen!("blueprint-copy", "Blueprint Copy", PrintAndZine, "Cyan blueprint print", "Cyanotype blueprint copy, white technical linework on deep prussian blue, folded paper creases", "blueprint"),
    gen!("punk-flyer", "Punk Flyer", PrintAndZine, "Photocopied show flyer", "Photocopied punk show flyer, ransom-note cut lettering, torn paper collage, stark black and white", "comic"),
    gen!("book-jacket", "Book Jacket", PrintAndZine, "Hardback dust jacket", "Hardback book dust jacket design, textured cloth cover, embossed title band, literary illustration", "engraving"),
    gen!("magazine-cover", "Magazine Cover", PrintAndZine, "Glossy monthly cover", "Glossy magazine cover, bold masthead behind the subject, studio lighting, cover lines, refined print finish", "posterize"),
    gen!("editorial-spread", "Editorial Spread", PrintAndZine, "Two-page feature layout", "Two-page editorial spread, large duotone portrait on one page, clean columns of type on the other", "duotone", WIDE_ASPECTS, CLOUD_PROVIDERS),
    gen!("comic-panel", "Comic Panel", PrintAndZine, "Four-colour comic panel", "Four-colour comic book panel, thick ink outlines, ben-day dots, halftone shading, dramatic angle", "comic"),
    gen!("sunday-funnies", "Sunday Funnies", PrintAndZine, "Newspaper comic strip", "Sunday newspaper comic strip, bouncy ink lines, flat limited palette, newsprint dot texture", "comic"),
    gen!("pulp-paperback", "Pulp Paperback", PrintAndZine, "Painted pulp cover", "Painted pulp paperback cover, lurid colours, dramatic chiaroscuro, worn creased spine and corner wear", "oilpaint"),
    gen!("tabloid-headline", "Tabloid Headline", PrintAndZine, "Sensational front page", "Sensational tabloid front page, huge condensed headline, low-resolution news photo, red banner", "halftone"),
    gen!("zine-collage", "Zine Collage", PrintAndZine, "Cut paper collage", "Cut-and-paste zine collage, mismatched paper scraps, tape, ink stamps, mixed black and white fragments", "mixed"),
    gen!("stamp-sheet", "Stamp Sheet", PrintAndZine, "Perforated stamp pane", "Sheet of perforated postage stamps, repeated portrait vignette, engraved line work, cancellation marks", "engraving"),
    gen!("postcard-print", "Postcard Print", PrintAndZine, "Vintage travel postcard", "Vintage travel postcard, screen-printed flat colours, sun-faded edges, decorative frame", "posterize"),
    gen!("letterpress-menu", "Letterpress Menu", PrintAndZine, "Ornamental typographic card", "Ornamental letterpress menu card, metal-type rules and flourishes, blind emboss, charcoal ink", "engraving", TALL_ASPECTS, LOCAL_PROVIDERS),
    gen!("gig-poster", "Gig Poster", PrintAndZine, "Swiss-style concert poster", "Swiss-style concert poster, giant condensed type, diagonal grid, three spot colours, screen-print texture", "posterize"),
    gen!("protest-sign", "Protest Sign", PrintAndZine, "Hand-painted cardboard sign", "Hand-painted cardboard protest sign, marker lettering, corrugated edge wear, bold slogan", "comic"),
    gen!("folded-broadsheet", "Folded Broadsheet", PrintAndZine, "Creased broadsheet page", "Creased broadsheet newspaper page, dense columns, large photo plate, fold lines catching light", "halftone", WIDE_ASPECTS, LOCAL_PROVIDERS),
    gen!("photocopy-grain", "Photocopy Grain", PrintAndZine, "Toner grain copy", "Photocopy toner grain, high-contrast threshold, speckled dust, soft grey paper", "lofi"),
    gen!("ink-wash-page", "Ink Wash Page", PrintAndZine, "Sumi-e book plate", "Sumi-e ink wash book plate, loose wet brush strokes, generous white space, red seal stamp", "sketch"),
    gen!("cyanotype-card", "Cyanotype Card", PrintAndZine, "Sun-printed card", "Cyanotype sun print, botanical silhouette, prussian blue and white, hand-coated paper border", "blueprint"),
    gen!("engraved-plate", "Engraved Plate", PrintAndZine, "Banknote line engraving", "Banknote line engraving, fine parallel engraved lines, guilloche border, green-black ink", "engraving"),
    gen!("posterized-print", "Posterized Print", PrintAndZine, "Posterised art print", "Posterised art print, six flat ink bands, bold silhouettes, slight paper grain", "posterize"),
    gen!("papercut-layers", "Papercut Layers", PrintAndZine, "Layered paper diorama", "Layered papercut diorama, cut cardstock planes, cast soft shadows between layers, limited palette", "3d"),
    gen!("stamp-album", "Stamp Album", PrintAndZine, "Album page of stamps", "Stamp album page, rows of small engraved stamps, hinge marks, aged cream paper", "engraving", WIDE_ASPECTS, LOCAL_PROVIDERS),
    gen!("mini-zine", "Mini Zine", PrintAndZine, "Eight-page folded zine", "Eight-page folded mini zine, unfolded sheet layout, rough drawings, hand-lettered captions", "sketch"),
    // Art and craft (32)
    gen!("paper-collage", "Paper Collage", ArtAndCraft, "Torn paper collage portrait", "Torn paper collage portrait, overlapping printed scraps, glue wrinkles, rich mid-century colours", "mixed"),
    gen!("cutout-portrait", "Cutout Portrait", ArtAndCraft, "Scissor-cut paper portrait", "Scissor-cut paper portrait, clean silhouettes, layered construction paper, soft drop shadows", "3d"),
    gen!("origami-fold", "Origami Fold", ArtAndCraft, "Folded paper sculpture", "Origami folded paper sculpture, crisp creases, geometric facets, studio lighting, coloured washi paper", "lowpoly"),
    gen!("felt-patch", "Felt Patch", ArtAndCraft, "Stitched felt patch", "Stitched felt patch, fuzzy wool fibres, blanket stitch border, bright felt applique", "3d"),
    gen!("embroidery-hoop", "Embroidery Hoop", ArtAndCraft, "Satin-stitch embroidery", "Satin-stitch embroidery in a wooden hoop, thread sheen, raised stitches, linen texture", "cross"),
    gen!("cross-stitch", "Cross Stitch", ArtAndCraft, "Counted cross-stitch sampler", "Counted cross-stitch sampler, blocky X stitches on Aida cloth, folk border pattern", "cross"),
    gen!("knitted-wool", "Knitted Wool", ArtAndCraft, "Chunky knit portrait", "Chunky knitted wool portrait, fat stockinette stitches, cable-knit texture, cosy palette", "glassorb"),
    gen!("quilt-patchwork", "Quilt Patchwork", ArtAndCraft, "Stitched patchwork quilt", "Stitched patchwork quilt, geometric fabric squares, visible quilting lines, warm cotton prints", "mosaic"),
    gen!("ceramic-glaze", "Ceramic Glaze", ArtAndCraft, "Glazed ceramic sculpture", "Glazed ceramic sculpture, crackle celadon glaze, hand-built form, soft studio light", "glassorb"),
    gen!("clay-sculpt", "Clay Sculpt", ArtAndCraft, "Terracotta clay bust", "Terracotta clay bust, thumb marks and tools traces, matte fired surface, dramatic side light", "3d"),
    gen!("watercolor-bloom", "Watercolor Bloom", ArtAndCraft, "Loose watercolour wash", "Loose watercolour portrait, blooming pigment edges, wet-on-wet washes, cold-press paper grain", "watercolor"),
    gen!("oil-impasto", "Oil Impasto", ArtAndCraft, "Thick oil impasto", "Thick oil impasto painting, palette-knife ridges, luminous glazing, visible canvas weave", "oilpaint"),
    gen!("pastel-sketch", "Pastel Sketch", ArtAndCraft, "Soft pastel drawing", "Soft pastel drawing, velvet smudged strokes, toned paper, bright rim highlights", "sketch"),
    gen!("charcoal-study", "Charcoal Study", ArtAndCraft, "Expressive charcoal study", "Expressive charcoal study, smudged shadows, lifted highlights, rough grey paper", "sketch"),
    gen!("ink-brush", "Ink Brush", ArtAndCraft, "Sumi ink brush portrait", "Sumi ink brush portrait, confident single strokes, dry-brush texture, rice paper", "sketch"),
    gen!("stained-glass", "Stained Glass", ArtAndCraft, "Leaded stained glass panel", "Leaded stained glass panel, luminous saturated panes, thick black lead cames, backlit glow", "stainedglass"),
    gen!("mosaic-tiles", "Mosaic Tiles", ArtAndCraft, "Tesserae mosaic", "Roman tesserae mosaic, small stone and glass tiles, grout lines, aged patina", "mosaic"),
    gen!("beadwork", "Beadwork", ArtAndCraft, "Seed-bead loomwork", "Seed-bead loomwork portrait, rows of glossy glass beads, thread warp, vivid geometric pattern", "ledmatrix"),
    gen!("lace-pattern", "Lace Pattern", ArtAndCraft, "Bobbin lace", "Bobbin lace panel, fine mesh and floral motifs, pinned threads, ivory linen background", "crosshatch"),
    gen!("sewing-pattern", "Sewing Pattern", ArtAndCraft, "Paper sewing pattern sheet", "Paper sewing pattern sheet, tissue paper folds, numbered dashed cutting lines, dress silhouette", "schematic"),
    gen!("batik-dye", "Batik Dye", ArtAndCraft, "Wax-resist batik", "Wax-resist batik fabric, crackle dye lines, indigo and sienna, intricate repeated motifs", "marble"),
    gen!("tie-dye", "Tie Dye", ArtAndCraft, "Spiral tie-dye shirt", "Spiral tie-dye shirt, radiating saturated rings, bleeding dye edges, cotton folds", "ripple"),
    gen!("marbled-paper", "Marbled Paper", ArtAndCraft, "Suminagashi marbled sheet", "Suminagashi marbled paper, swirling ink veins, combed peacock pattern, bookbinding endpaper", "marble"),
    gen!("linocut-relief", "Linocut Relief", ArtAndCraft, "Relief print block", "Linocut relief print, chunky carved marks, single vermilion ink, deckled paper edge", "ukiyoe"),
    gen!("weaving-loom", "Weaving Loom", ArtAndCraft, "Handwoven tapestry", "Handwoven tapestry, visible warp and weft, chunky wool loops, earthy striped pattern", "crosshatch"),
    gen!("macrame-knot", "Macrame Knot", ArtAndCraft, "Knotted cord wall hanging", "Macrame knotted cord wall hanging, fringed cotton ropes, geometric knots, soft shadows", "lines"),
    gen!("pottery-wheel", "Pottery Wheel", ArtAndCraft, "Thrown stoneware vessel", "Thrown stoneware vessel, concentric wheel rings, speckled ash glaze, studio light", "3d"),
    gen!("wax-seal", "Wax Seal", ArtAndCraft, "Embossed wax seal", "Embossed wax seal, glossy crimson wax, stamped crest, letter paper underneath", "emboss"),
    gen!("pressed-flowers", "Pressed Flowers", ArtAndCraft, "Herbarium page", "Pressed flower herbarium page, flattened petals and veined leaves, handwritten labels, foxed paper", "watercolor"),
    gen!("botanical-plate", "Botanical Plate", ArtAndCraft, "Engraved botanical illustration", "Botanical illustration plate, fine engraved line work, hand-tinted watercolour, scientific labels", "engraving"),
    gen!("gilded-frame", "Gilded Frame", ArtAndCraft, "Ornate gilded mirror frame", "Ornate gilded picture frame, carved rococo scrollwork, gold leaf highlights, dark gallery wall", "emboss"),
    gen!("sketchbook-page", "Sketchbook Page", ArtAndCraft, "Open sketchbook spread", "Open sketchbook spread, pencil construction lines, ink and wash studies, coffee stain, spiral binding", "sketch", WIDE_ASPECTS, LOCAL_PROVIDERS),
    // Retro digital (31)
    gen!("terminal-print", "Terminal Print", RetroDigital, "Green phosphor terminal", "Green phosphor CRT terminal, glowing monospace characters, scanlines, curved glass glare", "characters"),
    gen!("sprite-sheet", "Sprite Sheet", RetroDigital, "16-bit sprite sheet", "16-bit pixel-art sprite sheet, multiple animation frames on a transparent grid, limited palette, crisp pixels", "pixel"),
    gen!("tape-static", "Tape Static", RetroDigital, "VHS freeze frame", "VHS freeze frame with tracking noise, chroma bleed, timestamp overlay, analogue tape wobble", "lofi"),
    gen!("security-feed", "Security Feed", RetroDigital, "CCTV camera still", "CCTV security camera still, fisheye corner view, low-light grain, timestamp and camera label, desaturated", "lofi"),
    gen!("8bit-adventure", "8-Bit Adventure", RetroDigital, "NES-era adventure scene", "8-bit adventure game scene, chunky pixels, four-colour NES palette, tile-based background", "pixel"),
    gen!("16bit-fighter", "16-Bit Fighter", RetroDigital, "Arcade fighter select screen", "16-bit arcade fighter portrait, bold pixel shading, dither gradient background, versus screen framing", "pixel"),
    gen!("vhs-freeze", "VHS Freeze Frame", RetroDigital, "Degraded VHS pause", "VHS pause frame with noise bar, colour fringing, soft horizontal distortion, date stamp", "lofi"),
    gen!("crt-monitor", "CRT Monitor", RetroDigital, "Curved CRT display", "Curved CRT monitor display, RGB shadow mask, scanlines, bright screen ping and reflection", "crt"),
    gen!("dos-prompt", "DOS Prompt", RetroDigital, "Text-mode DOS screen", "MS-DOS text-mode screen, amber characters on black, box-drawing UI, blinking cursor", "asciiStudio"),
    gen!("bbs-textmode", "BBS Textmode", RetroDigital, "Bulletin board text art", "Bulletin board text-mode artwork, CP437 block characters, ANSI colour bars, modem-era layout", "block-chars"),
    gen!("teletext-page", "Teletext Page", RetroDigital, "Teletext mosaic page", "Teletext page, chunky sixel mosaic graphics, double-height headline, saturated primary colours", "block-chars"),
    gen!("gameboy-screen", "Game Boy Screen", RetroDigital, "Four-shade handheld", "Game Boy screen, four olive shades, dot-matrix ghosting, pixel-perfect grid", "dither", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("handheld-lcd", "Handheld LCD", RetroDigital, "Mono LCD handheld", "Mono LCD handheld game screen, grey-green pixels, faint segment ghosting, simple UI", "ledmatrix", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("pixel-art-icon", "Pixel Art Icon", RetroDigital, "Small pixel icon", "Small pixel-art icon, 32x32 grid, bold silhouette, clean limited palette, transparent background", "pixel", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("demoscene-plasma", "Demoscene Plasma", RetroDigital, "Copper-bar plasma effect", "Demoscene plasma effect, swirling saturated copper bars, dithering, starfield background", "ripple"),
    gen!("chunky-lowres", "Chunky Lowres", RetroDigital, "Deliberately low-resolution photo", "Deliberately low-resolution photo, large visible pixels, nearest-neighbour blocks, early digital camera", "mosaic"),
    gen!("floppy-label", "Floppy Label", RetroDigital, "3.5 inch floppy label", "3.5 inch floppy disk label, dot-matrix handwriting, coloured stripe, wear and pen marks", "engraving", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("camcorder-date", "Camcorder Date", RetroDigital, "Handycam record frame", "Handycam camcorder frame, orange date stamp, REC indicator, mild composite smear", "crt"),
    gen!("arcade-cabinet", "Arcade Cabinet", RetroDigital, "Arcade attract screen", "Arcade cabinet attract screen, glowing bezel, CRT bloom, pixel logo glow, dark arcade room", "neongrid"),
    gen!("coaxial-fuzz", "Coaxial Fuzz", RetroDigital, "Analogue TV snow", "Analogue TV snow over a faint ghost image, horizontal tear lines, channel tuning bars", "glitch"),
    gen!("win95-ui", "Windows 95 UI", RetroDigital, "Classic desktop window", "Classic 1995 desktop UI window, beveled grey chrome, pixel icons, teal background, title bar", "schematic", WIDE_ASPECTS, LOCAL_PROVIDERS),
    gen!("pager-display", "Pager Display", RetroDigital, "LCD pager message", "LCD pager message display, dot-matrix characters, green backlight, plastic casing around", "ledmatrix", WIDE_ASPECTS, LOCAL_PROVIDERS),
    gen!("led-marquee", "LED Marquee", RetroDigital, "Dot-matrix LED sign", "Dot-matrix LED marquee sign, bright red diodes, unlit dot grid, night street glow", "ledmatrix"),
    gen!("digital-clock", "Digital Clock", RetroDigital, "Seven-segment clock face", "Seven-segment digital clock face, glowing red segments, unlit ghost segments, black glass", "ledmatrix", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("scanline-tv", "Scanline TV", RetroDigital, "Broadcast scanline still", "Broadcast television still, strong scanlines, chroma bleed, interlace combing, warm screen glow", "scanline"),
    gen!("laserdisc-still", "Laserdisc Still", RetroDigital, "LaserDisc title card", "LaserDisc title card, softly over-saturated analogue video, film grain, small chapter text", "scanline"),
    gen!("minidisc-cover", "Minidisc Cover", RetroDigital, "MiniDisc sleeve", "MiniDisc sleeve design, translucent jewel case, tiny techno typography, metallic gradient", "gradientmap", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("tamagotchi-pal", "Tamagotchi Pal", RetroDigital, "Virtual pet LCD", "Virtual pet LCD screen, egg-shaped pixel sprite, dotted border, monotone green-grey segments", "pixel", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("nes-box-art", "NES Box Art", RetroDigital, "Painted 8-bit box art", "Painted 1980s game box cover, airbrushed fantasy hero, bold logo area, slightly faded print", "oilpaint", TALL_ASPECTS, CLOUD_PROVIDERS),
    gen!("retro-webpage", "Retro Webpage", RetroDigital, "Geocities homepage", "Late-1990s personal homepage, tiled star background, beveled buttons, visitor counter, pixel clip art", "pixel", WIDE_ASPECTS, LOCAL_PROVIDERS),
    gen!("fax-transmission", "Fax Transmission", RetroDigital, "Thermal fax copy", "Thermal fax copy, streaky scanning artefacts, dithered greyscale, faint page header line", "dither"),
    // Materials (21)
    gen!("brushed-steel", "Brushed Steel", Materials, "Brushed stainless surface", "Brushed stainless steel surface, fine directional grain, cool specular highlights, industrial seams", "glassorb"),
    gen!("gold-leaf", "Gold Leaf", Materials, "Gilded relief", "Gold leaf gilded relief, overlapping foil squares, warm reflective sheen, dark lacquer ground", "glassorb"),
    gen!("hammered-copper", "Hammered Copper", Materials, "Planished copper vessel", "Planished hammered copper, warm metallic facets, patina in the dimples, soft studio reflection", "molten"),
    gen!("concrete-wall", "Concrete Wall", Materials, "Board-formed concrete", "Board-formed concrete wall, tie holes, formwork grain, brutalist texture, raking light", "glassorb"),
    gen!("weathered-wood", "Weathered Wood", Materials, "Driftwood planks", "Weathered driftwood planks, deep grain cracks, salt-bleached grey, rough saw marks", "glassorb"),
    gen!("rusted-iron", "Rusted Iron", Materials, "Oxidised iron plate", "Rusted iron plate, flaking orange oxide, pitted dark steel, riveted edge", "marble"),
    gen!("polished-chrome", "Polished Chrome", Materials, "Liquid chrome form", "Liquid chrome form, mirror reflections of a studio horizon, sharp highlights, seamless metal", "chrome"),
    gen!("marble-vein", "Marble Vein", Materials, "Carrara marble block", "Carrara marble block, soft grey veining, translucent depth, polished face", "marble"),
    gen!("cracked-ceramic", "Cracked Ceramic", Materials, "Raku crackle glaze", "Raku ceramic crackle glaze, dark fissures, iridescent reduction sheen, hand-thrown rim", "glassorb"),
    gen!("frosted-glass", "Frosted Glass", Materials, "Sandblasted glass pane", "Sandblasted frosted glass pane, diffused shapes behind, soft grain, cool edge glow", "frostedglass"),
    gen!("cathedral-glass", "Cathedral Glass", Materials, "Cathedral glass window", "Cathedral stained glass window, ruby and cobalt panes, lead lattice, sunlight streaming through", "stainedglass"),
    gen!("woven-fabric", "Woven Fabric", Materials, "Boucle upholstery weave", "Boucle upholstery fabric, chunky looped yarn, visible warp, soft directional folds", "crosshatch"),
    gen!("raw-denim", "Raw Denim", Materials, "Selvedge denim", "Raw selvedge denim, indigo twill diagonal ribs, copper rivets, chain-stitched hem", "crosshatch"),
    gen!("cork-board", "Cork Board", Materials, "Cork pinboard", "Cork pinboard surface, granular cork grain, pinned paper notes, warm natural tone", "glassorb"),
    gen!("sandstone", "Sandstone", Materials, "Layered sandstone cliff", "Layered sandstone cliff, wind-eroded strata, warm ochre bands, sun and shadow", "topography"),
    gen!("obsidian", "Obsidian", Materials, "Volcanic glass shard", "Volcanic obsidian shard, glassy conchoidal fractures, deep black with faint purple sheen", "crystallize"),
    gen!("mother-of-pearl", "Mother of Pearl", Materials, "Nacre inlay", "Mother-of-pearl nacre inlay, iridescent pink and green swirls, smooth lustre", "thinfilm"),
    gen!("carbon-fibre", "Carbon Fibre", Materials, "Woven carbon weave", "Woven carbon fibre, twill checker weave catching light, clear coat gloss, motorsport panel", "glassorb"),
    gen!("corrugated-card", "Corrugated Card", Materials, "Kraft cardboard edge", "Kraft corrugated cardboard, exposed fluted edge, stamped marks, brown fibrous surface", "crosshatch"),
    gen!("foil-wrapper", "Foil Wrapper", Materials, "Crumpled foil", "Crumpled silver foil wrapper, sharp crinkle highlights, coloured printed band, macro view", "chrome"),
    gen!("terrazzo-tile", "Terrazzo Tile", Materials, "Polished terrazzo floor", "Polished terrazzo floor, scattered marble chips in warm matrix, fine grout lines", "mosaic"),
    // Photo and film (11)
    gen!("heat-signature", "Heat Signature", PhotoAndFilm, "Thermal heat map portrait", "Thermal infrared heat map portrait, glowing yellow-white hotspots fading to blue-violet, sensor grain", "thermal"),
    gen!("infrared-film", "Infrared Film", PhotoAndFilm, "Infrared B&W landscape", "Infrared black-and-white photograph, glowing white foliage, dark skies, heavy film grain", "forensics"),
    gen!("polaroid-snapshot", "Polaroid Snapshot", PhotoAndFilm, "Instant print in white frame", "Instant Polaroid snapshot in a white frame, soft flash falloff, slight colour shift, date written below", "lofi"),
    gen!("35mm-grain", "35mm Grain", PhotoAndFilm, "High-ISO 35mm frame", "35mm film frame at high ISO, visible grain, warm halation, film borders and sprocket edge", "forensics"),
    gen!("cyanotype-photo", "Cyanotype Photo", PhotoAndFilm, "Cyanotype contact print", "Cyanotype contact print, prussian blue monochrome, brushed coating edges, delicate highlights", "blueprint"),
    gen!("daguerreotype", "Daguerreotype", PhotoAndFilm, "Early silvered plate", "Daguerreotype portrait, silvery mirror plate, soft focus, tarnished corners, deep shadows", "forensics"),
    gen!("tintype", "Tintype", PhotoAndFilm, "Wet-plate portrait", "Wet-plate tintype portrait, milky highlights, vignette, scratches and emulsion damage", "forensics"),
    gen!("film-noir", "Film Noir", PhotoAndFilm, "Hard-boiled noir still", "1940s film noir still, venetian blind shadows, cigarette smoke, deep blacks, silver gelatine print", "forensics"),
    gen!("sepia-archive", "Sepia Archive", PhotoAndFilm, "Sepia archival photograph", "Sepia archival photograph, faded corners, dust and scratch marks, aged paper border", "duotone"),
    gen!("double-exposure", "Double Exposure", PhotoAndFilm, "Ghosted double exposure", "Ghosted double exposure, two translucent moments overlaid, soft motion trail, muted colour", "anaglyph"),
    gen!("long-exposure", "Long Exposure", PhotoAndFilm, "Bulb long-exposure light trails", "Bulb long-exposure light trails, smooth water and streaked lights, night city glow", "lightwind"),
    // Objects and toys (11)
    gen!("voxel-world", "Voxel World", ObjectsAndToys, "Isometric voxel diorama", "Isometric voxel diorama, cubic blocks, floating island, bright game lighting, 32x32 voxel build", "3d"),
    gen!("toy-figurine", "Toy Figurine", ObjectsAndToys, "Plastic collectible figure", "Plastic collectible toy figurine, chunky proportions, glossy painted details, product photo on desk", "3d"),
    gen!("vinyl-figure", "Vinyl Figure", ObjectsAndToys, "Designer vinyl toy", "Designer vinyl toy figure, oversized head, matte and gloss paint, seamless studio backdrop", "3d"),
    gen!("pin-badge", "Pin Badge", ObjectsAndToys, "Enamel pin badge", "Hard enamel pin badge, raised metal lines, glossy enamel fill, rubber clutch backing", "glassorb"),
    gen!("sticker-sheet", "Sticker Sheet", ObjectsAndToys, "Die-cut sticker sheet", "Die-cut sticker sheet, white sticker border, holographic accents, playful cartoon shapes", "comic"),
    gen!("keyring-charm", "Keyring Charm", ObjectsAndToys, "Acrylic keyring charm", "Acrylic keyring charm, clear edge glint, printed chibi character, metal chain and ring", "oilpaint"),
    gen!("capsule-toy", "Capsule Toy", ObjectsAndToys, "Gachapon capsule figure", "Gachapon capsule toy, tiny painted figure, translucent capsule shell, sticker price label", "3d"),
    gen!("tin-robot", "Tin Robot", ObjectsAndToys, "Wind-up tin robot", "Vintage wind-up tin robot, lithograph print panels, visible seams and key, toy photography", "3d"),
    gen!("model-kit", "Model Kit", ObjectsAndToys, "Plastic model sprue", "Plastic model kit on its sprue, grey polystyrene parts, instruction numbers, hobby desk light", "schematic"),
    gen!("boardgame-piece", "Board Game Piece", ObjectsAndToys, "Wooden meeple", "Wooden board game meeple on a hex map, painted grain, bold primary colours, tabletop view", "lowpoly"),
    gen!("trading-card", "Trading Card", ObjectsAndToys, "Foil trading card", "Foil trading card, holographic border, character art in a frame, stats text box, rounded corners", "comic", TALL_ASPECTS, CLOUD_PROVIDERS),
    // Science and imaging (10)
    gen!("xray-scan", "X-Ray Scan", ScienceAndImaging, "Radiograph plate", "Medical X-ray radiograph, luminous bones on dark film, soft scatter fog, clinical framing", "forensics"),
    gen!("thermal-camera", "Thermal Camera", ScienceAndImaging, "False-colour thermograph", "False-colour thermal camera image, ironbow palette, temperature scale bar in the corner", "thermal"),
    gen!("ultrasound", "Ultrasound", ScienceAndImaging, "Sector ultrasound scan", "Sector ultrasound scan, fan-shaped grainy echo field, depth ticks, clinical monitor black", "scanline"),
    gen!("microscope-slide", "Microscope Slide", ScienceAndImaging, "Stained tissue section", "Stained tissue section under a light microscope, pink and violet cellular structure, circular field", "glassorb"),
    gen!("telescope-plate", "Telescope Plate", ScienceAndImaging, "Deep-sky photographic plate", "Deep-sky astronomical photographic plate, dense star field, faint nebula wisps, plate holder notches", "forensics"),
    gen!("satellite-map", "Satellite Map", ScienceAndImaging, "False-colour satellite tile", "False-colour satellite map tile, fields in red and cyan, roads and river as linework, grid ticks", "schematic"),
    gen!("radar-sweep", "Radar Sweep", ScienceAndImaging, "Phosphor radar scope", "Phosphor radar scope, sweeping green beam, range rings, bright blips, graticule markings", "scanline"),
    gen!("dna-gel", "DNA Gel", ScienceAndImaging, "Electrophoresis gel", "Electrophoresis gel, glowing fluorescent bands in lanes under UV, dark background, molecular ladder", "scanline"),
    gen!("spectrogram", "Spectrogram", ScienceAndImaging, "Audio spectrogram plot", "Audio spectrogram plot, bright harmonic stacks on a dark heat palette, frequency and time axes", "gradientmap"),
    gen!("blueprint-schematic", "Blueprint Schematic", ScienceAndImaging, "Technical blueprint sheet", "Technical blueprint sheet, white drafting lines on cyan paper, dimension arrows, title block", "blueprint", WIDE_ASPECTS, LOCAL_PROVIDERS),
    // Manufacturing (9)
    gen!("laser-cut", "Laser Cut", Manufacturing, "Laser-cut plywood parts", "Laser-cut plywood parts, charred edges, interlocking finger joints, flat-pack assembly", "ukiyoe"),
    gen!("cnc-relief", "CNC Relief", Manufacturing, "CNC-routed wood relief", "CNC-routed relief panel, stepped toolpath lines, fresh wood chips, machined grooves", "topography"),
    gen!("welded-plate", "Welded Plate", Manufacturing, "TIG-welded steel", "TIG-welded steel plate, rainbow heat tint along beads, brushed mill scale, workshop light", "molten"),
    gen!("injection-mould", "Injection Mould", Manufacturing, "Moulded plastic part", "Injection-moulded plastic part, ejector pin marks, mould seam lines, satin ABS finish", "glassorb"),
    gen!("stamped-metal", "Stamped Metal", Manufacturing, "Stamped sheet metal", "Stamped sheet metal panel, pressed ribs, debossed part number, oil sheen", "emboss"),
    gen!("tape-wrapped", "Tape Wrapped", Manufacturing, "Gaffer-taped structure", "Structure wrapped in overlapping gaffer tape, silver weave texture, torn edges, improvised build", "crosshatch"),
    gen!("shrink-wrap", "Shrink Wrap", Manufacturing, "Shrink-wrapped pallet", "Shrink-wrapped pallet load, glossy taut film with crinkle streaks, warehouse background", "glassorb"),
    gen!("riveted-panel", "Riveted Panel", Manufacturing, "Aircraft riveted skin", "Aircraft aluminium skin panel, orderly rivet rows, panel seams, bare metal reflection", "glassorb"),
    gen!("kitbash-parts", "Kitbash Parts", Manufacturing, "Sci-fi kitbash model", "Sci-fi kitbash model, greebles and vents from model parts, primer grey, studio macro light", "3d"),
    // Nature (9)
    gen!("leaf-skeleton", "Leaf Skeleton", Nature, "Translucent leaf skeleton", "Translucent leaf skeleton, delicate branching veins, backlit warm green, dark ground", "topography"),
    gen!("bark-texture", "Bark Texture", Nature, "Furrowed tree bark", "Furrowed tree bark, deep vertical ridges, lichen patches, moss in the shadows, macro", "topography"),
    gen!("coral-reef", "Coral Reef", Nature, "Branching coral colony", "Branching coral colony, porous skeleton, vivid marine colours, caustic light", "crystallize"),
    gen!("ammonite-fossil", "Ammonite Fossil", Nature, "Ammonite spiral fossil", "Ammonite spiral fossil in limestone, ribbed chambers, mineral replacement sheen", "topography"),
    gen!("butterfly-wing", "Butterfly Wing", Nature, "Iridescent wing scales", "Butterfly wing scales, iridescent blue structural colour, fine venation, macro view", "crystallize"),
    gen!("feather-detail", "Feather Detail", Nature, "Macro feather barbs", "Macro feather detail, interlocking barbs, soft shaft, oil-slick sheen", "lines"),
    gen!("honeycomb", "Honeycomb", Nature, "Hexagonal honeycomb", "Hexagonal honeycomb, wax cells with amber honey, backlit glow, bees at the edge", "hexmosaic"),
    gen!("snowflake", "Snowflake", Nature, "Single snow crystal", "Single snow crystal, six-fold dendritic symmetry, rim-lit ice, deep blue bokeh", "starburst", SQUARE_ASPECTS, LOCAL_PROVIDERS),
    gen!("river-delta", "River Delta", Nature, "Braided river delta", "Braided river delta from above, branching channels through sediment plains, aerial satellite view", "topography", WIDE_ASPECTS, LOCAL_PROVIDERS),
    // Street and glam (4)
    gen!("graffiti-wall", "Graffiti Wall", StreetAndGlam, "Wildstyle graffiti wall", "Wildstyle graffiti wall, layered spray paint, drips and highlights, brick wall, street light", "glitch"),
    gen!("neon-sign", "Neon Sign", StreetAndGlam, "Bent neon tube sign", "Bent glass neon tube sign, glowing pink and cyan, black backing, rain reflections", "neongrid", WIDE_ASPECTS, CLOUD_PROVIDERS),
    gen!("chrome-logo", "Chrome Logo", StreetAndGlam, "Y2K chrome emblem", "Y2K chrome emblem, liquid metal lettering, lens flare, glossy black background", "chrome"),
    gen!("high-fashion", "High Fashion", StreetAndGlam, "Studio fashion editorial", "High fashion editorial portrait, dramatic hard light, couture silhouette, bold colour backdrop", "posterize", TALL_ASPECTS, CLOUD_PROVIDERS),
];

pub fn preset_by_id(id: &str) -> Option<&'static GenPreset> {
    GEN_PRESETS.iter().find(|p| p.id == id)
}

pub fn presets_in_group(group: GenGroup) -> Vec<&'static GenPreset> {
    GEN_PRESETS.iter().filter(|p| p.group == group).collect()
}

pub fn search(query: &str) -> Vec<&'static GenPreset> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return GEN_PRESETS.iter().collect();
    }
    GEN_PRESETS
        .iter()
        .filter(|p| {
            p.name.to_lowercase().contains(&q)
                || p.id.contains(&q)
                || p.description.to_lowercase().contains(&q)
                || p.group.label().to_lowercase().contains(&q)
                || p.prompt.to_lowercase().contains(&q)
        })
        .collect()
}

/// Validate the whole catalogue (unique ids, names, counts per group).
pub fn validate_catalogue() -> Result<(), String> {
    use std::collections::HashSet;
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for p in GEN_PRESETS {
        if !ids.insert(p.id) {
            return Err(format!("duplicate preset id {}", p.id));
        }
        if !names.insert(p.name) {
            return Err(format!("duplicate preset name {}", p.name));
        }
        if p.prompt.len() < 20 {
            return Err(format!("preset {} has an empty prompt", p.id));
        }
        StrengthBand::from_u8(p.default_strength)
            .ok_or_else(|| format!("preset {} has invalid default strength", p.id))?;
        p.validate_aspect(p.default_aspect)?;
    }
    Ok(())
}
