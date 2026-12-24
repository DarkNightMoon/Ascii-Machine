//! ComfyUI local provider: server detection, workflow execution, progress,
//! cancellation and output retrieval over the ComfyUI HTTP API.

use crate::provider::{
    dimensions_for, GenProgress, GenerateRequest, GeneratedImage, ImageProvider, ProviderStatus,
};
use glyph_core::{codes, GlyphError, GlyphResult};
use glyph_media::decode_png;
use serde_json::{json, Value as Json};
use std::time::{Duration, Instant};

pub const DEFAULT_URL: &str = "http://127.0.0.1:8188";

pub struct ComfyUi {
    pub base_url: String,
    pub checkpoint: String,
}

impl ComfyUi {
    pub fn new(base_url: impl Into<String>, checkpoint: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            checkpoint: checkpoint.into(),
        }
    }

    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .into()
    }

    /// Build the API-format prompt graph for a text-to-image (or img2img) run.
    pub fn build_workflow(&self, req: &GenerateRequest, seed: u64) -> GlyphResult<Json> {
        let (w, h) = dimensions_for(&req.aspect, &req.resolution)
            .map_err(|e| GlyphError::new(codes::INVALID_PARAMETER, e))?;
        let steps = 24;
        let strength = (req.strength / 100.0).clamp(0.05, 1.0);
        let mut graph = serde_json::Map::new();
        graph.insert("3".into(), json!({ "class_type": "KSampler", "inputs": {
            "seed": seed, "steps": steps, "cfg": 6.5, "sampler_name": "euler", "scheduler": "normal", "denoise": strength,
            "model": ["4", 0], "positive": ["6", 0], "negative": ["7", 0], "latent_image": ["5", 0]
        }}));
        graph.insert("4".into(), json!({ "class_type": "CheckpointLoaderSimple", "inputs": { "ckpt_name": self.checkpoint } }));
        graph.insert("5".into(), if req.source_jpeg.is_some() && req.consent_to_send_source {
            json!({ "class_type": "VAEEncode", "inputs": { "pixels": ["10", 0], "vae": ["4", 2] } })
        } else {
            json!({ "class_type": "EmptyLatentImage", "inputs": { "width": w, "height": h, "batch_size": 1 } })
        });
        graph.insert(
            "10".into(),
            json!({ "class_type": "LoadImage", "inputs": { "image": "glyph-source.png" } }),
        );
        graph.insert("6".into(), json!({ "class_type": "CLIPTextEncode", "inputs": { "text": req.prompt, "clip": ["4", 1] } }));
        graph.insert("7".into(), json!({ "class_type": "CLIPTextEncode", "inputs": { "text": req.negative, "clip": ["4", 1] } }));
        graph.insert("8".into(), json!({ "class_type": "VAEDecode", "inputs": { "samples": ["3", 0], "vae": ["4", 2] } }));
        graph.insert("9".into(), json!({ "class_type": "SaveImage", "inputs": { "filename_prefix": "glyph", "images": ["8", 0] } }));
        Ok(Json::Object(graph))
    }

    fn get_json(&self, path: &str) -> Result<Json, String> {
        let mut res = Self::agent()
            .get(&format!("{}{}", self.base_url, path))
            .call()
            .map_err(|e| e.to_string())?;
        let text = res.body_mut().read_to_string().map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
}

impl ImageProvider for ComfyUi {
    fn id(&self) -> &'static str {
        "comfyui"
    }
    fn name(&self) -> &'static str {
        "ComfyUI (local)"
    }
    fn is_local(&self) -> bool {
        true
    }
    fn status(&self) -> ProviderStatus {
        if self.base_url.is_empty() {
            return ProviderStatus::NotConfigured;
        }
        match self.get_json("/system_stats") {
            Ok(_) => ProviderStatus::Ready,
            Err(_) => ProviderStatus::Offline,
        }
    }

    fn models(&self) -> Vec<String> {
        self.get_json("/object_info/CheckpointLoaderSimple")
            .ok()
            .and_then(|v| {
                v.pointer("/CheckpointLoaderSimple/input/required/ckpt_name/0")
                    .and_then(|a| a.as_array())
                    .cloned()
            })
            .map(|a| {
                a.into_iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn cancel(&self) {
        let _ = Self::agent()
            .post(&format!("{}/interrupt", self.base_url))
            .send_empty();
    }

    fn generate(
        &self,
        req: &GenerateRequest,
        progress: &mut dyn FnMut(GenProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> GlyphResult<GeneratedImage> {
        if self.status() != ProviderStatus::Ready {
            return Err(GlyphError::new(
                codes::GEN_PROVIDER_UNAVAILABLE,
                format!("ComfyUI server not reachable at {}", self.base_url),
            ));
        }
        if req.source_jpeg.is_some() && !req.consent_to_send_source {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "source media is only sent to a provider with explicit consent",
            ));
        }
        let seed = req.seed.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64 % 1_000_000_000)
                .unwrap_or(42)
        });
        progress(GenProgress {
            percent: Some(0),
            phase: "queued".into(),
            message: "Submitting workflow".into(),
        });
        let workflow = self.build_workflow(req, seed)?;
        let mut client_id = String::from("glyph");
        client_id.push_str(&format!("-{}", std::process::id()));
        let body = json!({ "prompt": workflow, "client_id": client_id });
        let agent = Self::agent();
        let mut res = agent
            .post(&format!("{}/prompt", self.base_url))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(|e| {
                GlyphError::new(
                    codes::GEN_FAILED,
                    format!("ComfyUI rejected the workflow: {e}"),
                )
            })?;
        let resp: Json = serde_json::from_str(
            &res.body_mut()
                .read_to_string()
                .map_err(|e| GlyphError::new(codes::GEN_FAILED, e.to_string()))?,
        )
        .map_err(|e| GlyphError::new(codes::GEN_FAILED, e.to_string()))?;
        if let Some(err) = resp.get("error") {
            return Err(GlyphError::new(
                codes::GEN_FAILED,
                format!("ComfyUI error: {err}"),
            ));
        }
        let prompt_id = resp
            .get("prompt_id")
            .and_then(|p| p.as_str())
            .ok_or_else(|| GlyphError::new(codes::GEN_FAILED, "ComfyUI returned no prompt id"))?
            .to_string();
        let started = Instant::now();
        let timeout = Duration::from_secs(600);
        loop {
            if cancelled() {
                self.cancel();
                return Err(GlyphError::new(codes::GEN_FAILED, "generation cancelled"));
            }
            if started.elapsed() > timeout {
                self.cancel();
                return Err(GlyphError::new(
                    codes::GEN_TIMEOUT,
                    "ComfyUI did not finish within 10 minutes",
                ));
            }
            std::thread::sleep(Duration::from_millis(400));
            let hist = match self.get_json(&format!("/history/{prompt_id}")) {
                Ok(h) => h,
                Err(_) => continue,
            };
            let Some(entry) = hist.get(&prompt_id) else {
                let pct = (started.elapsed().as_secs_f32() / 60.0).min(0.95);
                progress(GenProgress {
                    percent: Some((pct * 100.0) as u8),
                    phase: "generating".into(),
                    message: "ComfyUI is rendering".into(),
                });
                continue;
            };
            if let Some(status) = entry.pointer("/status/status_str").and_then(|s| s.as_str()) {
                if status == "error" {
                    let msg = entry
                        .pointer("/status/messages")
                        .map(|m| m.to_string())
                        .unwrap_or_default();
                    return Err(GlyphError::new(
                        codes::GEN_FAILED,
                        format!("ComfyUI workflow failed: {msg}"),
                    ));
                }
            }
            let images = entry
                .pointer("/outputs/9/images")
                .and_then(|i| i.as_array())
                .cloned()
                .unwrap_or_default();
            if images.is_empty() {
                return Err(GlyphError::new(
                    codes::GEN_FAILED,
                    "ComfyUI finished without an output image",
                ));
            }
            let img = &images[0];
            let filename = img.get("filename").and_then(|f| f.as_str()).unwrap_or("");
            let subfolder = img.get("subfolder").and_then(|f| f.as_str()).unwrap_or("");
            let kind = img.get("type").and_then(|f| f.as_str()).unwrap_or("output");
            progress(GenProgress {
                percent: Some(95),
                phase: "fetching".into(),
                message: "Retrieving output".into(),
            });
            let url = format!(
                "{}/view?filename={}&subfolder={}&type={}",
                self.base_url,
                urlencode(filename),
                urlencode(subfolder),
                urlencode(kind)
            );
            let mut out = agent.get(&url).call().map_err(|e| {
                GlyphError::new(codes::GEN_FAILED, format!("could not fetch output: {e}"))
            })?;
            let bytes = out
                .body_mut()
                .read_to_vec()
                .map_err(|e| GlyphError::new(codes::GEN_FAILED, e.to_string()))?;
            let bitmap = decode_png(&bytes)?;
            progress(GenProgress {
                percent: Some(100),
                phase: "done".into(),
                message: "Image received".into(),
            });
            return Ok(GeneratedImage {
                bitmap,
                provider: self.id().to_string(),
                model: Some(self.checkpoint.clone()),
                seed: Some(seed),
                revised_prompt: None,
            });
        }
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
