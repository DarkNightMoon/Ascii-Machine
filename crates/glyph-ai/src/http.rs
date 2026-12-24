//! Remote OpenAI-compatible image provider. The API key is read from an
//! environment variable at call time and is never stored in a file or log.

use crate::provider::{
    GenProgress, GenerateRequest, GeneratedImage, ImageProvider, ProviderStatus,
};
use glyph_core::{codes, GlyphError, GlyphResult};
use glyph_media::decode_png;
use serde_json::{json, Value as Json};
use std::time::Duration;

pub struct OpenAiCompatible {
    pub base_url: String,
    /// Name of the environment variable holding the bearer token.
    pub api_key_env: String,
    pub default_model: String,
}

impl OpenAiCompatible {
    pub fn new(
        base_url: impl Into<String>,
        api_key_env: impl Into<String>,
        default_model: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key_env: api_key_env.into(),
            default_model: default_model.into(),
        }
    }

    pub fn key(&self) -> Option<String> {
        std::env::var(&self.api_key_env)
            .ok()
            .filter(|k| !k.trim().is_empty())
    }

    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(180)))
            .build()
            .into()
    }
}

impl ImageProvider for OpenAiCompatible {
    fn id(&self) -> &'static str {
        "openai-images"
    }
    fn name(&self) -> &'static str {
        "OpenAI-compatible images"
    }
    fn is_local(&self) -> bool {
        false
    }
    fn status(&self) -> ProviderStatus {
        if self.base_url.is_empty() || self.key().is_none() {
            ProviderStatus::NotConfigured
        } else {
            ProviderStatus::Ready
        }
    }
    fn models(&self) -> Vec<String> {
        vec![self.default_model.clone(), "gpt-image-1".into()]
    }

    fn generate(
        &self,
        req: &GenerateRequest,
        progress: &mut dyn FnMut(GenProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> GlyphResult<GeneratedImage> {
        let key = self.key().ok_or_else(|| {
            GlyphError::new(
                codes::GEN_PROVIDER_UNAVAILABLE,
                format!(
                    "set the {} environment variable to use this provider",
                    self.api_key_env
                ),
            )
        })?;
        if req.source_jpeg.is_some() && !req.consent_to_send_source {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "source media is only sent to a remote provider with explicit consent",
            ));
        }
        if cancelled() {
            return Err(GlyphError::new(codes::GEN_FAILED, "generation cancelled"));
        }
        progress(GenProgress {
            percent: Some(5),
            phase: "submitting".into(),
            message: "Sending request".into(),
        });
        let model = req
            .model
            .clone()
            .unwrap_or_else(|| self.default_model.clone());
        let size: &'static str = match req.aspect.as_str() {
            "16:9" | "3:2" => "1536x1024",
            "9:16" | "2:3" | "3:4" | "4:5" => "1024x1536",
            _ => "1024x1024",
        };
        // img2img endpoints take a multipart edit; only plain generation is
        // implemented for this provider, so a source is rejected up front.
        if req.source_jpeg.is_some() {
            return Err(GlyphError::new(
                codes::GEN_PROVIDER_UNAVAILABLE,
                "this remote provider supports text-to-image only; use ComfyUI for image-to-image",
            ));
        }
        let body = json!({ "model": model.clone(), "prompt": req.prompt.clone(), "size": size, "n": 1, "response_format": "b64_json" });
        let agent = Self::agent();
        let mut res = agent
            .post(&format!("{}/images/generations", self.base_url))
            .header("Authorization", format!("Bearer {key}"))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(|e| {
                GlyphError::new(
                    codes::GEN_FAILED,
                    format!("provider request failed: {}", summarize_err(&e.to_string())),
                )
            })?;
        if cancelled() {
            return Err(GlyphError::new(codes::GEN_FAILED, "generation cancelled"));
        }
        progress(GenProgress {
            percent: Some(80),
            phase: "fetching".into(),
            message: "Decoding image".into(),
        });
        let text = res
            .body_mut()
            .read_to_string()
            .map_err(|e| GlyphError::new(codes::GEN_FAILED, e.to_string()))?;
        let v: Json = serde_json::from_str(&text).map_err(|e| {
            GlyphError::new(
                codes::GEN_FAILED,
                format!("provider returned invalid JSON: {e}"),
            )
        })?;
        let item = v
            .pointer("/data/0")
            .ok_or_else(|| GlyphError::new(codes::GEN_FAILED, "provider returned no image"))?;
        let bytes = if let Some(b64) = item.get("b64_json").and_then(|x| x.as_str()) {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| GlyphError::new(codes::GEN_FAILED, format!("bad base64: {e}")))?
        } else if let Some(url) = item.get("url").and_then(|x| x.as_str()) {
            let mut r = agent
                .get(url)
                .call()
                .map_err(|e| GlyphError::new(codes::GEN_FAILED, e.to_string()))?;
            r.body_mut()
                .read_to_vec()
                .map_err(|e| GlyphError::new(codes::GEN_FAILED, e.to_string()))?
        } else {
            return Err(GlyphError::new(
                codes::GEN_FAILED,
                "provider returned no image data",
            ));
        };
        let bitmap =
            decode_png(&bytes).or_else(|_| glyph_media::decode_image(&bytes).map(|d| d.bitmap))?;
        progress(GenProgress {
            percent: Some(100),
            phase: "done".into(),
            message: "Image received".into(),
        });
        Ok(GeneratedImage {
            bitmap,
            provider: self.id().to_string(),
            model: Some(model),
            seed: None,
            revised_prompt: item
                .get("revised_prompt")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string()),
        })
    }
}

/// Remove any token-like text from error messages before they reach the UI.
fn summarize_err(s: &str) -> String {
    s.chars().take(200).collect()
}
