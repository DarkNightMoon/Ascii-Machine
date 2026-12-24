mod common;
use glyph_ai::*;
use glyph_core::{codes, Bitmap, GlyphError, GlyphResult};
use std::sync::atomic::{AtomicU32, Ordering};

struct FakeProvider {
    fail: bool,
    calls: AtomicU32,
}

impl ImageProvider for FakeProvider {
    fn id(&self) -> &'static str {
        "comfyui"
    }
    fn name(&self) -> &'static str {
        "Fake"
    }
    fn is_local(&self) -> bool {
        true
    }
    fn status(&self) -> ProviderStatus {
        ProviderStatus::Ready
    }
    fn generate(
        &self,
        req: &GenerateRequest,
        progress: &mut dyn FnMut(GenProgress),
        _c: &dyn Fn() -> bool,
    ) -> GlyphResult<GeneratedImage> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        progress(GenProgress {
            percent: Some(50),
            phase: "generating".into(),
            message: req.prompt.clone(),
        });
        if self.fail {
            return Err(GlyphError::new(codes::GEN_FAILED, "model exploded"));
        }
        Ok(GeneratedImage {
            bitmap: common::sample_bitmap(32, 32),
            provider: "comfyui".into(),
            model: None,
            seed: Some(1),
            revised_prompt: None,
        })
    }
}

fn request() -> GenerateRequest {
    let mut r = Generator::request_for("bit-press", 65.0, "1:1", "2K", "bold").unwrap();
    r.prompt = "test".into();
    r
}

#[test]
fn ledger_debit_refund_rollover_and_rate_limit() {
    let mut l = Ledger::new(Plan::Free, 0);
    assert_eq!(l.available(), 3);
    l.debit(2);
    assert_eq!(l.plan_credits, 1);
    l.refund(2);
    assert_eq!(l.bought, 2);
    l.debit(3); // 1 plan + 2 bought
    assert_eq!(l.available(), 0);
    // Rate limit: 10 attempts per minute.
    let mut l2 = Ledger::new(Plan::ProMonthly, 1_000_000);
    for i in 0..RATE_LIMIT_COUNT as u64 {
        assert_eq!(l2.rate_limited_for_ms(1_000_000 + i), 0);
        l2.record_attempt(1_000_000 + i);
    }
    let wait = l2.rate_limited_for_ms(1_000_000 + 9);
    assert!(wait > 0 && wait <= RATE_LIMIT_WINDOW_MS);
    assert_eq!(
        l2.rate_limited_for_ms(1_000_000 + RATE_LIMIT_WINDOW_MS + 1),
        0
    );
    // Period rollover.
    l2.debit(l2.plan_credits);
    assert_eq!(l2.plan_credits, 0);
    l2.refresh(1_000_000 + Plan::ProMonthly.period_ms());
    assert_eq!(l2.plan_credits, Plan::ProMonthly.period_credits());
}

#[test]
fn preflight_checks_preset_strength_source_and_credits() {
    let mut g = Generator::with_providers(
        vec![Box::new(FakeProvider {
            fail: false,
            calls: AtomicU32::new(0),
        })],
        Ledger::new(Plan::Free, 0),
        true,
    );
    let r = request();
    assert_eq!(g.preflight(&r, "comfyui", 0).unwrap(), 2);
    let mut bad = request();
    bad.resolution = "1K".into();
    bad.strength = 5.0;
    assert!(g.preflight(&bad, "comfyui", 0).is_err());
    let mut huge = request();
    huge.source_jpeg = Some(vec![0u8; MAX_SOURCE_BYTES + 1]);
    huge.consent_to_send_source = true;
    assert_eq!(
        g.preflight(&huge, "comfyui", 0).unwrap_err().code,
        codes::GEN_SOURCE_TOO_LARGE
    );
    let mut noconsent = request();
    noconsent.source_jpeg = Some(vec![1, 2, 3]);
    assert!(g.preflight(&noconsent, "comfyui", 0).is_err());
    let mut unknown = request();
    unknown.preset_id = "nope".into();
    assert!(g.preflight(&unknown, "comfyui", 0).is_err());
    assert!(g.preflight(&request(), "other", 0).is_err());
    // Unknown provider.
    assert!(g.preflight(&request(), "nope", 0).is_err());
    // Out of credits: 3 credits, 2K costs 2 → second successful run succeeds, third is blocked? 3-2=1 left.
    g.generate(&r, "comfyui", 0, &mut |_| {}, &|| false)
        .unwrap();
    assert_eq!(g.ledger.available(), 1);
}

#[test]
fn failure_refunds_and_records_history() {
    let p = FakeProvider {
        fail: true,
        calls: AtomicU32::new(0),
    };
    let mut g = Generator::with_providers(vec![Box::new(p)], Ledger::new(Plan::Free, 0), true);
    let err = g
        .generate(&request(), "comfyui", 10, &mut |_| {}, &|| false)
        .unwrap_err();
    assert_eq!(err.code, codes::GEN_FAILED);
    assert_eq!(g.ledger.available(), 3);
    assert_eq!(g.ledger.history.len(), 1);
    assert!(g.ledger.history[0].failed && g.ledger.history[0].refunded);
}

#[test]
fn success_debits_and_dimensions() {
    let p = FakeProvider {
        fail: false,
        calls: AtomicU32::new(0),
    };
    let mut g = Generator::with_providers(vec![Box::new(p)], Ledger::new(Plan::Free, 0), true);
    let mut req = request();
    req.resolution = "1K".into();
    let img = g
        .generate(&req, "comfyui", 10, &mut |_| {}, &|| false)
        .unwrap();
    assert_eq!(img.bitmap.width, 32);
    assert_eq!(g.ledger.available(), 2);
    assert!(!g.ledger.history[0].failed);
    assert_eq!(dimensions_for("1:1", "1K").unwrap(), (1024, 1024));
    let (w, h) = dimensions_for("16:9", "2K").unwrap();
    assert_eq!((w, h), (2048, 1152));
    assert!(dimensions_for("1:1", "9K").is_err());
}

#[test]
fn comfyui_workflow_shape() {
    let c = ComfyUi::new("http://127.0.0.1:1", "model.safetensors");
    let wf = c.build_workflow(&request(), 7).unwrap();
    assert_eq!(wf["3"]["class_type"], "KSampler");
    assert!(wf["3"]["inputs"]["positive"].is_array());
    assert_eq!(wf["9"]["class_type"], "SaveImage");
    assert_eq!(c.status(), ProviderStatus::Offline);
}

#[test]
fn source_jpeg_is_bounded() {
    let jpg = Generator::source_jpeg(&common::sample_bitmap(2048, 1024)).unwrap();
    assert!(jpg.len() <= MAX_SOURCE_BYTES);
    assert!(jpg.starts_with(&[0xFF, 0xD8]));
    let _ = Bitmap::new(1, 1, [0, 0, 0, 255]);
}
