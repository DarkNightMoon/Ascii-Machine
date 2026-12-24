//! Generation engine: validates preset, limits and credits, calls the chosen
//! provider, refunds on model failure and records history.

use crate::comfyui::ComfyUi;
use crate::http::OpenAiCompatible;
use crate::ledger::{HistoryEntry, Ledger, Plan, MAX_SOURCE_BYTES, RATE_LIMIT_WINDOW_MS};
use crate::provider::{
    dimensions_for, GenProgress, GenerateRequest, GeneratedImage, ImageProvider, ProviderStatus,
};
use glyph_core::{codes, Bitmap, GlyphError, GlyphResult};
use glyph_presets::{preset_by_id, StrengthBand};

pub struct Generator {
    providers: Vec<Box<dyn ImageProvider>>,
    pub ledger: Ledger,
    /// Set once the account is signed in (cloud providers need it).
    pub signed_in: bool,
}

impl Generator {
    /// Local ComfyUI (default address) plus an optional OpenAI-compatible
    /// endpoint configured through environment variables:
    /// `GLYPH_AI_BASE_URL`, `GLYPH_AI_KEY_ENV` (name of the key variable),
    /// `GLYPH_AI_MODEL`.
    pub fn with_defaults(now_ms: u64, plan: Plan) -> Self {
        let comfy_url =
            std::env::var("GLYPH_COMFYUI_URL").unwrap_or_else(|_| "http://127.0.0.1:8188".into());
        let checkpoint = std::env::var("GLYPH_COMFYUI_CHECKPOINT")
            .unwrap_or_else(|_| "v1-5-pruned-emaonly.safetensors".into());
        let mut providers: Vec<Box<dyn ImageProvider>> =
            vec![Box::new(ComfyUi::new(comfy_url, checkpoint))];
        if let Ok(base) = std::env::var("GLYPH_AI_BASE_URL") {
            let key_env =
                std::env::var("GLYPH_AI_KEY_ENV").unwrap_or_else(|_| "GLYPH_AI_API_KEY".into());
            let model = std::env::var("GLYPH_AI_MODEL").unwrap_or_else(|_| "gpt-image-1".into());
            providers.push(Box::new(OpenAiCompatible::new(base, key_env, model)));
        }
        Self {
            providers,
            ledger: Ledger::new(plan, now_ms),
            signed_in: false,
        }
    }

    pub fn with_providers(
        providers: Vec<Box<dyn ImageProvider>>,
        ledger: Ledger,
        signed_in: bool,
    ) -> Self {
        Self {
            providers,
            ledger,
            signed_in,
        }
    }

    pub fn register(&mut self, p: Box<dyn ImageProvider>) {
        self.providers.push(p);
    }

    pub fn providers(&self) -> Vec<(&'static str, &'static str, bool, ProviderStatus)> {
        self.providers
            .iter()
            .map(|p| (p.id(), p.name(), p.is_local(), p.status()))
            .collect()
    }

    pub fn provider(&self, id: &str) -> Option<&dyn ImageProvider> {
        self.providers
            .iter()
            .find(|p| p.id() == id)
            .map(|b| b.as_ref())
    }

    /// Pick the first ready provider matching the preset (local preferred).
    pub fn choose_provider(&self, preset_id: &str) -> GlyphResult<&dyn ImageProvider> {
        let preset = preset_by_id(preset_id).ok_or_else(|| {
            GlyphError::new(
                codes::UNKNOWN_PARAMETER,
                format!("unknown generative preset '{preset_id}'"),
            )
        })?;
        let mut ready = self
            .providers
            .iter()
            .filter(|p| preset.supports_provider(p.id()) && p.status() == ProviderStatus::Ready);
        ready.next().map(|b| b.as_ref()).ok_or_else(|| GlyphError::new(codes::GEN_PROVIDER_UNAVAILABLE, "no supported generative provider is ready; start ComfyUI or configure a remote provider"))
    }

    /// Cheap checks that must pass before any credit is spent.
    pub fn preflight(
        &mut self,
        req: &GenerateRequest,
        provider_id: &str,
        now_ms: u64,
    ) -> GlyphResult<u32> {
        let preset = preset_by_id(&req.preset_id).ok_or_else(|| {
            GlyphError::new(
                codes::UNKNOWN_PARAMETER,
                format!("unknown generative preset '{}'", req.preset_id),
            )
        })?;
        preset
            .validate_strength(req.strength)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        preset
            .validate_aspect(&req.aspect)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        let credits = preset
            .credits(&req.resolution)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        if !preset.supports_provider(provider_id) {
            return Err(GlyphError::new(
                codes::GEN_PROVIDER_UNAVAILABLE,
                format!(
                    "preset '{}' does not support provider '{provider_id}'",
                    preset.id
                ),
            ));
        }
        let provider = self.provider(provider_id).ok_or_else(|| {
            GlyphError::new(
                codes::GEN_PROVIDER_UNAVAILABLE,
                format!("unknown provider '{provider_id}'"),
            )
        })?;
        if !provider.is_local() && !self.signed_in {
            return Err(GlyphError::gen_sign_in_required());
        }
        if req.source_jpeg.is_some() && !req.consent_to_send_source {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "source media is only sent with explicit consent",
            ));
        }
        if let Some(src) = &req.source_jpeg {
            if src.len() > MAX_SOURCE_BYTES {
                return Err(GlyphError::new(
                    codes::GEN_SOURCE_TOO_LARGE,
                    format!(
                        "source image is {:.1} MB; the generative limit is {} MB",
                        src.len() as f64 / 1048576.0,
                        MAX_SOURCE_BYTES / 1048576
                    ),
                ));
            }
        }
        self.ledger.refresh(now_ms);
        let retry = self.ledger.rate_limited_for_ms(now_ms);
        if retry > 0 {
            return Err(GlyphError::gen_rate_limited(retry));
        }
        let _ = RATE_LIMIT_WINDOW_MS;
        if self.ledger.available() < credits as u32 {
            return Err(GlyphError::gen_out_of_credits(
                credits as u32,
                self.ledger.available(),
            ));
        }
        let _ = dimensions_for(&req.aspect, &req.resolution)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        Ok(credits as u32)
    }

    /// Run a generation: validate, debit, call provider, refund on failure.
    pub fn generate(
        &mut self,
        req: &GenerateRequest,
        provider_id: &str,
        now_ms: u64,
        progress: &mut dyn FnMut(GenProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> GlyphResult<GeneratedImage> {
        let credits = self.preflight(req, provider_id, now_ms)?;
        self.ledger.record_attempt(now_ms);
        self.ledger.debit(credits);
        let provider = self
            .providers
            .iter()
            .find(|p| p.id() == provider_id)
            .expect("checked in preflight");
        let result = provider.generate(req, progress, cancelled);
        match result {
            Ok(img) => {
                self.ledger.history.push(HistoryEntry {
                    at_ms: now_ms,
                    preset_id: req.preset_id.clone(),
                    prompt: req.prompt.clone(),
                    strength: req.strength,
                    aspect: req.aspect.clone(),
                    resolution: req.resolution.clone(),
                    credits,
                    provider: provider_id.to_string(),
                    failed: false,
                    refunded: false,
                });
                Ok(img)
            }
            Err(e) => {
                // A model failure refunds automatically; cancellation before
                // the model ran (preflight errors) never debited.
                self.ledger.refund(credits);
                let mut entry = HistoryEntry {
                    at_ms: now_ms,
                    preset_id: req.preset_id.clone(),
                    prompt: req.prompt.clone(),
                    strength: req.strength,
                    aspect: req.aspect.clone(),
                    resolution: req.resolution.clone(),
                    credits,
                    provider: provider_id.to_string(),
                    failed: true,
                    refunded: true,
                };
                entry.refunded = true;
                self.ledger.history.push(entry);
                Err(e)
            }
        }
    }

    /// Build a request from preset defaults and a user direction string.
    pub fn request_for(
        preset_id: &str,
        strength: f32,
        aspect: &str,
        resolution: &str,
        direction: &str,
    ) -> GlyphResult<GenerateRequest> {
        let preset = preset_by_id(preset_id).ok_or_else(|| {
            GlyphError::new(
                codes::UNKNOWN_PARAMETER,
                format!("unknown generative preset '{preset_id}'"),
            )
        })?;
        let band: StrengthBand = preset
            .validate_strength(strength)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        let _ = band;
        preset
            .validate_aspect(aspect)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        preset
            .validate_resolution(resolution)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        let prompt = preset
            .render_prompt(strength, direction)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        Ok(GenerateRequest {
            preset_id: preset.id.to_string(),
            prompt,
            negative: preset.negative.to_string(),
            strength,
            aspect: aspect.to_string(),
            width: 0,
            height: 0,
            resolution: resolution.to_string(),
            source_jpeg: None,
            consent_to_send_source: false,
            model: None,
            seed: None,
            tags: Vec::new(),
        })
    }

    /// Encode a source bitmap as a JPEG (long edge at most 1024px) for
    /// image-to-image generation.
    pub fn source_jpeg(src: &Bitmap) -> GlyphResult<Vec<u8>> {
        let long = src.width.max(src.height).max(1);
        let scale = (1024.0 / long as f32).min(1.0);
        let w = ((src.width as f32 * scale).round() as u32).max(1);
        let h = ((src.height as f32 * scale).round() as u32).max(1);
        let mut small = Bitmap::new(w, h, [0, 0, 0, 255]);
        for y in 0..h {
            for x in 0..w {
                let p = src.get_clamped(
                    ((x as f32 + 0.5) * src.width as f32 / w as f32) as i32,
                    ((y as f32 + 0.5) * src.height as f32 / h as f32) as i32,
                );
                small.set(x as i32, y as i32, [p[0], p[1], p[2], 255]);
            }
        }
        let bytes = glyph_media::encode_still(&small, "jpeg", 90)?;
        if bytes.len() > MAX_SOURCE_BYTES {
            return Err(GlyphError::new(
                codes::GEN_SOURCE_TOO_LARGE,
                "encoded source exceeds the 12 MB generative limit",
            ));
        }
        Ok(bytes)
    }
}
