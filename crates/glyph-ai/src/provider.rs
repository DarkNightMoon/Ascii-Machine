//! Provider abstraction shared by ComfyUI and remote endpoints.

use glyph_core::{Bitmap, GlyphResult};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderStatus {
    /// Server found and reachable.
    Ready,
    /// Not configured (no URL or no key).
    NotConfigured,
    /// Configured but the server is not running / unreachable.
    Offline,
}

#[derive(Clone, Debug)]
pub struct GenerateRequest {
    pub preset_id: String,
    pub prompt: String,
    pub negative: String,
    pub strength: f32,
    pub aspect: String,
    pub width: u32,
    pub height: u32,
    pub resolution: String,
    /// Source image bytes (JPEG) to send. `None` for text-to-image.
    pub source_jpeg: Option<Vec<u8>>,
    /// The user explicitly consented to sending source media to this provider.
    pub consent_to_send_source: bool,
    pub model: Option<String>,
    pub seed: Option<u64>,
    /// Template/config overrides from the preset.
    pub tags: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct GeneratedImage {
    pub bitmap: Bitmap,
    pub provider: String,
    pub model: Option<String>,
    pub seed: Option<u64>,
    pub revised_prompt: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct GenProgress {
    /// 0..=100 when known.
    pub percent: Option<u8>,
    pub phase: String,
    pub message: String,
}

pub trait ImageProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// True for providers that talk to a server on this machine.
    fn is_local(&self) -> bool;
    fn status(&self) -> ProviderStatus;
    fn generate(
        &self,
        req: &GenerateRequest,
        progress: &mut dyn FnMut(GenProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> GlyphResult<GeneratedImage>;
    /// Ask the provider to abort the in-flight job (ComfyUI interrupt or
    /// drop of the HTTP request at the next poll).
    fn cancel(&self) {}
    /// List selectable models when the provider supports it.
    fn models(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Pixel dimensions for an aspect ratio at a resolution (long edge 1K/2K/4K).
pub fn dimensions_for(aspect: &str, resolution: &str) -> Result<(u32, u32), String> {
    let long: u32 = match resolution {
        "1K" => 1024,
        "2K" => 2048,
        "4K" => 4096,
        other => return Err(format!("unknown resolution '{other}'")),
    };
    let (a, b) = aspect
        .split_once(':')
        .ok_or_else(|| format!("invalid aspect '{aspect}'"))?;
    let (aw, ah): (f32, f32) = (
        a.parse().map_err(|_| "bad aspect".to_string())?,
        b.parse().map_err(|_| "bad aspect".to_string())?,
    );
    if aw <= 0.0 || ah <= 0.0 {
        return Err("aspect must be positive".into());
    }
    let (w, h) = if aw >= ah {
        (long, (long as f32 * ah / aw).round() as u32)
    } else {
        ((long as f32 * aw / ah).round() as u32, long)
    };
    // Nearest multiple of 64 so latent models accept the size.
    let m = |v: u32| (((v as f32 / 64.0).round() as u32).max(1) * 64).min(4096);
    Ok((m(w), m(h)))
}
