mod common;
use glyph_core::State;
use glyph_presets::generative::search;
use glyph_presets::*;

#[test]
fn catalogue_has_171_presets_in_10_groups() {
    assert_eq!(GEN_PRESETS.len(), 171);
    assert_eq!(GenGroup::ALL.len(), 10);
    validate_catalogue().unwrap();
    let expected = [
        (GenGroup::PrintAndZine, 33),
        (GenGroup::ArtAndCraft, 32),
        (GenGroup::RetroDigital, 31),
        (GenGroup::Materials, 21),
        (GenGroup::PhotoAndFilm, 11),
        (GenGroup::ObjectsAndToys, 11),
        (GenGroup::ScienceAndImaging, 10),
        (GenGroup::Manufacturing, 9),
        (GenGroup::Nature, 9),
        (GenGroup::StreetAndGlam, 4),
    ];
    let mut total = 0;
    for (g, n) in expected {
        assert_eq!(g.count(), n, "group {}", g.id());
        total += n;
    }
    assert_eq!(total, 171);
}

#[test]
fn published_names_are_present_with_fields() {
    for name in [
        "Bit Press",
        "Terminal Print",
        "Heat Signature",
        "Riso Drum",
        "Sprite Sheet",
        "Voxel World",
        "Tape Static",
        "Security Feed",
    ] {
        let p = GEN_PRESETS
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert!(!p.id.is_empty());
        assert!(!p.description.is_empty());
        assert!(!p.prompt.is_empty());
        assert!(
            glyph_core::RenderMode::from_id(p.suggested_mode).is_some(),
            "{} has bad suggested mode {}",
            p.id,
            p.suggested_mode
        );
    }
}

#[test]
fn per_preset_validation_and_prompt() {
    for p in GEN_PRESETS {
        assert!(p.validate_strength(p.default_strength as f32).is_ok());
        assert!(p.validate_strength(5.0).is_err());
        assert!(p.validate_strength(101.0).is_err());
        assert!(p.validate_aspect(p.default_aspect).is_ok());
        assert!(p.validate_aspect("7:1").is_err());
        assert!(p.credits("1K").unwrap() >= 1);
        assert_eq!(p.credits("4K").unwrap(), 3);
        let prompt = p
            .render_prompt(p.default_strength as f32, "dramatic")
            .unwrap();
        assert!(prompt.contains("Extra direction: dramatic."));
        assert!(prompt.starts_with(p.prompt));
    }
}

#[test]
fn strength_bands() {
    assert_eq!(
        StrengthBand::from_strength(10.0).unwrap(),
        StrengthBand::Subtle
    );
    assert_eq!(
        StrengthBand::from_strength(30.0).unwrap(),
        StrengthBand::Subtle
    );
    assert_eq!(
        StrengthBand::from_strength(31.0).unwrap(),
        StrengthBand::Balanced
    );
    assert_eq!(
        StrengthBand::from_strength(60.0).unwrap(),
        StrengthBand::Balanced
    );
    assert_eq!(
        StrengthBand::from_strength(61.0).unwrap(),
        StrengthBand::Strong
    );
    assert_eq!(
        StrengthBand::from_strength(85.0).unwrap(),
        StrengthBand::Strong
    );
    assert_eq!(
        StrengthBand::from_strength(86.0).unwrap(),
        StrengthBand::Full
    );
    assert_eq!(
        StrengthBand::from_strength(100.0).unwrap(),
        StrengthBand::Full
    );
    assert!(StrengthBand::from_strength(0.0).is_err());
    assert!(StrengthBand::from_strength(9.0).is_err());
    assert!(StrengthBand::from_strength(f32::NAN).is_err());
}

#[test]
fn search_and_groups() {
    assert_eq!(presets_in_group(GenGroup::StreetAndGlam).len(), 4);
    assert!(search("voxel").iter().any(|p| p.id == "voxel-world"));
    assert_eq!(search("").len(), 171);
    assert!(search("zzzznothing").is_empty());
}

#[test]
fn recipe_matches_mode_ids() {
    for p in GEN_PRESETS {
        let r = Recipe::new(glyph_core::RenderMode::from_id(p.suggested_mode).unwrap());
        assert!(p.suggested_mode.contains(&r.mode));
    }
}

#[test]
fn recipe_reset_then_layer() {
    let mut r = Recipe::new(glyph_core::RenderMode::from_id("dither").unwrap());
    r.params.insert("contrast".into(), serde_json::json!(50));
    let a = r.apply(true).unwrap();
    assert_eq!(a.state.mode.id(), "dither");
    // A second state with a different param does not compound.
    let mut r2 = Recipe::new(glyph_core::RenderMode::from_id("dither").unwrap());
    let _ = State::with_mode(glyph_core::RenderMode::from_id("dither").unwrap());
    r2.params.insert("brightness".into(), serde_json::json!(20));
    let b = r2.apply(true).unwrap();
    assert_eq!(
        b.state.get("contrast"),
        State::with_mode(glyph_core::RenderMode::from_id("dither").unwrap()).get("contrast")
    );
}

#[test]
fn recipe_encode_decode_roundtrip_and_errors() {
    let mut r = Recipe::new(glyph_core::RenderMode::from_id("dither").unwrap());
    r.name = "Ink".into();
    r.params.insert("coverage".into(), serde_json::json!(55));
    let enc = r.encode();
    assert!(enc.starts_with("recipe:v1:"));
    let back = Recipe::decode(&enc).unwrap();
    assert_eq!(back.mode, r.mode);
    assert_eq!(back.params, r.params);
    let link = format!("https://example.test/app?{}&x=1", r.share_query());
    assert_eq!(Recipe::from_url(&link).unwrap().name, "Ink");
    assert!(Recipe::decode("recipe:v1:!!!").is_err());
    assert!(Recipe::decode("recipe:v2:e30").is_err());
    let bad = format!(
        "recipe:v1:{}",
        base64_encode(br#"{"v":1,"mode":"dither","bogus":1}"#)
    );
    assert_eq!(
        Recipe::decode(&bad).unwrap_err().code,
        glyph_core::codes::UNKNOWN_PARAMETER
    );
    let badmode = format!(
        "recipe:v1:{}",
        base64_encode(br#"{"v":1,"mode":"nonexistent"}"#)
    );
    assert_eq!(
        Recipe::decode(&badmode).unwrap_err().code,
        glyph_core::codes::INVALID_PARAMETER
    );
    let _ = base64_encode(b"");
}

fn base64_encode(b: &[u8]) -> String {
    use std::io::Write;
    // Tiny local base64 encoder so the test does not need a direct dependency.
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = Vec::new();
    for chunk in b.chunks(3) {
        let n = ((chunk[0] as u32) << 16)
            | ((*chunk.get(1).unwrap_or(&0) as u32) << 8)
            | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(alphabet[(n >> 18 & 63) as usize]);
        out.push(alphabet[(n >> 12 & 63) as usize]);
        if chunk.len() > 1 {
            out.push(alphabet[(n >> 6 & 63) as usize]);
        }
        if chunk.len() > 2 {
            out.push(alphabet[(n & 63) as usize]);
        }
    }
    let _ = std::io::stdout().flush();
    String::from_utf8(out).unwrap()
}

#[test]
fn recipe_file_and_library() {
    let dir = common::temp_dir("presets");
    let lib = Library::new(&dir);
    let mut r = Recipe::new(glyph_core::RenderMode::from_id("dither").unwrap());
    r.name = "My Look".into();
    let id = lib.save_user(&r, None).unwrap();
    assert_eq!(id, "my-look");
    let id2 = lib.save_user(&r, None).unwrap();
    assert_eq!(id2, "my-look-2");
    assert_eq!(lib.list_user().len(), 2);
    assert_eq!(lib.search_user("look").len(), 2);
    assert!(lib.audit().is_empty());
    std::fs::write(lib.recipes_dir().join("broken.glyphrecipe"), "{not json").unwrap();
    assert_eq!(lib.audit().len(), 1);
    lib.delete_user(&id).unwrap();
    assert!(lib.delete_user(&id).is_err());
    let p = dir.join("one.glyphrecipe");
    r.save_file(&p).unwrap();
    assert_eq!(Recipe::load_file(&p).unwrap().name, "My Look");
}
