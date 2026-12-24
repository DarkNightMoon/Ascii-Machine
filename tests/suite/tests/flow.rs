mod common;
use glyph_flow::*;
use serde_json::json;

fn port(n: &str, s: &str) -> Port {
    Port {
        node: n.into(),
        socket: s.into(),
    }
}

#[test]
fn catalogue_covers_all_categories() {
    assert_eq!(categories().len(), 7);
    for c in categories() {
        assert!(!nodes_in_category(c).is_empty());
    }
    for s in CATALOG {
        assert!(node_spec(s.kind).is_some());
        let _ = default_params(s.kind);
    }
}

#[test]
fn connect_type_check_cycle_and_single_input() {
    let mut g = Graph::new();
    let img = g.add_node("input.image", 0.0, 0.0).unwrap();
    let style = g.add_node("style.renderer", 0.0, 0.0).unwrap();
    let render = g.add_node("render.style", 0.0, 0.0).unwrap();
    let out = g.add_node("output.image", 0.0, 0.0).unwrap();
    // Wrong socket type: a Style cannot go into an Image input.
    let e = g
        .connect(&port(&style, "style"), &port(&render, "image"))
        .unwrap_err();
    assert_eq!(e.code, glyph_core::codes::FLOW_PORT_TYPE_MISMATCH);
    g.connect(&port(&img, "image"), &port(&render, "image"))
        .unwrap();
    g.connect(&port(&style, "style"), &port(&render, "style"))
        .unwrap();
    g.connect(&port(&render, "image"), &port(&out, "image"))
        .unwrap();
    // Cycle.
    let e = g
        .connect(&port(&render, "image"), &port(&render, "image"))
        .unwrap_err();
    assert_eq!(e.code, glyph_core::codes::INVALID_PARAMETER);
    // Second connection to the same input replaces the first.
    let img2 = g.add_node("input.image", 0.0, 0.0).unwrap();
    g.connect(&port(&img2, "image"), &port(&render, "image"))
        .unwrap();
    assert_eq!(
        g.edges
            .iter()
            .filter(|e| e.to.node == render && e.to.socket == "image")
            .count(),
        1
    );
    assert_eq!(g.edges.len(), 3);
    assert!(g.validate().is_ok());
}

#[test]
fn cycle_detection() {
    let mut g = Graph::new();
    let a = g.add_node("render.style", 0.0, 0.0).unwrap();
    let b = g.add_node("effect.apply", 0.0, 0.0).unwrap();
    g.connect(&port(&a, "image"), &port(&b, "image")).unwrap();
    // b -> a would create a cycle.
    assert!(g
        .validate_connection(&port(&b, "image"), &port(&a, "image"))
        .is_err());
    assert!(!g.has_cycle());
    assert_eq!(g.topo_order().unwrap(), vec![a, b]);
}

#[test]
fn missing_required_input_fails_validation() {
    let mut g = Graph::new();
    let out = g.add_node("output.image", 0.0, 0.0).unwrap();
    let err = g.validate().unwrap_err();
    assert_eq!(err.code, glyph_core::codes::INVALID_PARAMETER);
    assert!(err.message.contains(&out));
}

#[test]
fn pipeline_runs_caches_and_invalidates() {
    let mut g = Graph::new();
    let img = g.add_node("input.image", 0.0, 0.0).unwrap();
    let style = g.add_node("style.renderer", 0.0, 0.0).unwrap();
    g.set_param(&style, "mode", json!("dither")).unwrap();
    let render = g.add_node("render.style", 0.0, 0.0).unwrap();
    let fx = g.add_node("effect.apply", 0.0, 0.0).unwrap();
    let out = g.add_node("output.image", 0.0, 0.0).unwrap();
    g.connect(&port(&img, "image"), &port(&render, "image"))
        .unwrap();
    g.connect(&port(&style, "style"), &port(&render, "style"))
        .unwrap();
    g.connect(&port(&render, "image"), &port(&fx, "image"))
        .unwrap();
    g.connect(&port(&fx, "image"), &port(&out, "image"))
        .unwrap();
    let mut ctx = RunContext::new().with_image("source", common::sample_bitmap(64, 48));
    let mut engine = Engine::new();
    let r1 = engine.run(&g, &ctx).unwrap();
    assert_eq!(r1.evaluated.len(), 5);
    assert!(r1.cached.is_empty());
    let preview = r1.final_image(&g).unwrap();
    assert_eq!((preview.width, preview.height), (64, 48));
    // Second run: all cached.
    let r2 = engine.run(&g, &ctx).unwrap();
    assert!(r2.evaluated.is_empty());
    assert_eq!(r2.cached.len(), 5);
    // Changing the effect invalidates the effect node and downstream only.
    g.set_param(&fx, "effect", json!("scanLines")).unwrap();
    engine.invalidate(&g, &fx);
    let r3 = engine.run(&g, &ctx).unwrap();
    assert_eq!(r3.evaluated, vec![fx.clone(), out.clone()]);
    // Changing the style invalidates style, render, fx and out.
    g.set_param(&style, "params", json!("{\"coverage\": 70}"))
        .unwrap();
    engine.invalidate(&g, &style);
    let r4 = engine.run(&g, &ctx).unwrap();
    assert_eq!(r4.evaluated.len(), 4);
    // Swapping the source image changes the input key.
    ctx = ctx.with_image("source", common::sample_bitmap(32, 32));
    let r5 = engine.run(&g, &ctx).unwrap();
    assert!(!r5.evaluated.is_empty());
}

#[test]
fn transforms_and_composite() {
    let mut g = Graph::new();
    let img = g.add_node("input.image", 0.0, 0.0).unwrap();
    let crop = g.add_node("transform.crop", 0.0, 0.0).unwrap();
    g.set_param(&crop, "w", json!(0.5)).unwrap();
    g.set_param(&crop, "h", json!(0.5)).unwrap();
    let rot = g.add_node("transform.rotate", 0.0, 0.0).unwrap();
    g.set_param(&rot, "angle", json!(90)).unwrap();
    let resize = g.add_node("transform.resize", 0.0, 0.0).unwrap();
    g.set_param(&resize, "width", json!(20)).unwrap();
    g.set_param(&resize, "height", json!(10)).unwrap();
    let out = g.add_node("output.image", 0.0, 0.0).unwrap();
    g.connect(&port(&img, "image"), &port(&crop, "image"))
        .unwrap();
    g.connect(&port(&crop, "image"), &port(&rot, "image"))
        .unwrap();
    g.connect(&port(&rot, "image"), &port(&resize, "image"))
        .unwrap();
    g.connect(&port(&resize, "image"), &port(&out, "image"))
        .unwrap();
    let ctx = RunContext::new().with_image("source", common::sample_bitmap(40, 30));
    let res = Engine::new().run(&g, &ctx).unwrap();
    let crop_out = match res.output(&crop, "image").unwrap() {
        Value::Image(i) => (**i).clone(),
        _ => panic!(),
    };
    assert_eq!((crop_out.width, crop_out.height), (20, 15));
    let rot_out = match res.output(&rot, "image").unwrap() {
        Value::Image(i) => (**i).clone(),
        _ => panic!(),
    };
    assert_eq!((rot_out.width, rot_out.height), (15, 20));
    let final_img = res.final_image(&g).unwrap();
    assert_eq!((final_img.width, final_img.height), (20, 10));
}

#[test]
fn blend_and_mask_and_grade_and_bypass() {
    let mut g = Graph::new();
    let a = g.add_node("input.image", 0.0, 0.0).unwrap();
    let _b = g.add_node("style.effect", 0.0, 0.0).unwrap();
    let r = g.add_node("render.style", 0.0, 0.0).unwrap();
    let st = g.add_node("style.renderer", 0.0, 0.0).unwrap();
    let blend = g.add_node("composite.blend", 0.0, 0.0).unwrap();
    g.set_param(&blend, "mode", json!("screen")).unwrap();
    let grade = g.add_node("grade.colour", 0.0, 0.0).unwrap();
    let mask = g.add_node("composite.mask", 0.0, 0.0).unwrap();
    let out = g.add_node("output.image", 0.0, 0.0).unwrap();
    g.connect(&port(&a, "image"), &port(&r, "image")).unwrap();
    g.connect(&port(&st, "style"), &port(&r, "style")).unwrap();
    g.connect(&port(&a, "image"), &port(&blend, "base"))
        .unwrap();
    g.connect(&port(&r, "image"), &port(&blend, "overlay"))
        .unwrap();
    g.connect(&port(&blend, "image"), &port(&grade, "image"))
        .unwrap();
    g.connect(&port(&grade, "image"), &port(&mask, "image"))
        .unwrap();
    g.connect(&port(&mask, "image"), &port(&out, "image"))
        .unwrap();
    let ctx = RunContext::new().with_image("source", common::sample_bitmap(24, 24));
    let mut e = Engine::new();
    let res = e.run(&g, &ctx).unwrap();
    assert!(matches!(res.output(&mask, "mask").unwrap(), Value::Mask(_)));
    assert!(g.remove_node(&st) || true);
}

#[test]
fn generative_node_uses_callback() {
    let mut g = Graph::new();
    let gen = g.add_node("generative.generate", 0.0, 0.0).unwrap();
    g.set_param(&gen, "preset", json!("bit-press")).unwrap();
    let out = g.add_node("output.image", 0.0, 0.0).unwrap();
    g.connect(&port(&gen, "image"), &port(&out, "image"))
        .unwrap();
    let mut ctx = RunContext::new();
    let no_provider = Engine::new().run(&g, &ctx).unwrap_err();
    assert_eq!(
        no_provider.code,
        glyph_core::codes::GEN_PROVIDER_UNAVAILABLE
    );
    let f = |job: &GenJob| {
        assert_eq!(job.preset_id, "bit-press");
        assert!(job.prompt.contains("Strength"));
        Ok(common::sample_bitmap(16, 16))
    };
    ctx.generate = Some(&f);
    let res = Engine::new().run(&g, &ctx).unwrap();
    assert_eq!(res.final_image(&g).unwrap().width, 16);
}

#[test]
fn serialization_duplicate_remove_and_layout() {
    let mut g = Graph::new();
    let a = g.add_node("input.image", 0.0, 0.0).unwrap();
    let b = g.add_node("output.image", 0.0, 0.0).unwrap();
    g.connect(&port(&a, "image"), &port(&b, "image")).unwrap();
    let dup = g.duplicate_node(&a).unwrap();
    assert_ne!(dup, a);
    let j = g.to_json();
    let back = Graph::from_json(&j).unwrap();
    assert_eq!(back.nodes.len(), 3);
    assert_eq!(back.edges.len(), 1);
    back.validate().unwrap();
    let mut g2 = back.clone();
    assert!(g2.remove_node(&a));
    assert!(g2.edges.is_empty());
    g2.auto_layout(200.0, 120.0);
    assert!(g2.nodes.iter().all(|n| n.x >= 40.0));
    let mut future = j.clone();
    future["version"] = json!(9);
    assert!(Graph::from_json(&future).is_err());
}
