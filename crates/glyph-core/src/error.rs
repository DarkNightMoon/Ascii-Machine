//! Structured errors. Every failure carries a stable machine code and a
//! message that can be shown to the user as-is.

use serde::{Deserialize, Serialize};
use std::fmt;

pub type GlyphResult<T> = Result<T, GlyphError>;

/// Stable machine-readable codes. Never renumber or rename an existing code.
pub mod codes {
    pub const MEDIA_HARD_CEILING: &str = "media_hard_ceiling";
    pub const MEDIA_IMAGE_TOO_LARGE: &str = "media_image_too_large";
    pub const MEDIA_VIDEO_TOO_LARGE: &str = "media_video_too_large";
    pub const MEDIA_UNSUPPORTED_FORMAT: &str = "media_unsupported_format";
    pub const MEDIA_DECODE_FAILED: &str = "media_decode_failed";
    pub const MEDIA_CODEC_UNSUPPORTED: &str = "media_codec_unsupported";
    pub const MEDIA_FFMPEG_MISSING: &str = "media_ffmpeg_missing";
    pub const MEDIA_FFMPEG_FAILED: &str = "media_ffmpeg_failed";

    pub const STYLE_NEEDS_PRO: &str = "style_needs_pro";
    pub const EFFECT_NEEDS_PRO: &str = "effect_needs_pro";
    pub const UNKNOWN_PARAMETER: &str = "unknown_parameter";
    pub const INVALID_PARAMETER: &str = "invalid_parameter";

    pub const RECIPE_MALFORMED: &str = "recipe_malformed";
    pub const RECIPE_NEEDS_NEWER_VERSION: &str = "recipe_needs_newer_version";
    pub const RECIPE_NOT_FOUND: &str = "recipe_not_found";

    pub const EXPORT_SOURCE_TOO_LARGE: &str = "export_source_too_large";
    pub const EXPORT_FRAME_LIMIT: &str = "export_frame_limit";
    pub const EXPORT_GIF_LIMIT: &str = "export_gif_limit";
    pub const EXPORT_ANIMATION_FLOOR: &str = "export_animation_floor";
    pub const EXPORT_ENCODE_FAILED: &str = "export_encode_failed";
    pub const EXPORT_FORMAT_UNAVAILABLE: &str = "export_format_unavailable";

    pub const FLOW_INVALID_GRAPH: &str = "flow_invalid_graph";
    pub const FLOW_CYCLE: &str = "flow_cycle";
    pub const FLOW_PORT_TYPE_MISMATCH: &str = "flow_port_type_mismatch";
    pub const FLOW_UNKNOWN_NODE: &str = "flow_unknown_node";

    pub const GEN_SIGN_IN_REQUIRED: &str = "gen_sign_in_required";
    pub const GEN_OUT_OF_CREDITS: &str = "gen_out_of_credits";
    pub const GEN_RATE_LIMITED: &str = "gen_rate_limited";
    pub const GEN_SOURCE_TOO_LARGE: &str = "gen_source_too_large";
    pub const GEN_TIMEOUT: &str = "gen_timeout";
    pub const GEN_REFUND_FAILED: &str = "gen_refund_failed";
    pub const GEN_FAILED: &str = "gen_failed";
    pub const GEN_PROVIDER_UNAVAILABLE: &str = "gen_provider_unavailable";

    pub const STORAGE_ERROR: &str = "storage_error";
    pub const IO_ERROR: &str = "io_error";
    pub const UNSUPPORTED: &str = "unsupported";
}

/// A structured error: `{ "error": { "code", "message", "details" } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlyphError {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl GlyphError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: None,
        }
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn is(&self, code: &str) -> bool {
        self.code == code
    }

    /// Wrap into the JSON envelope used by the engine's service surface.
    pub fn envelope(&self) -> serde_json::Value {
        serde_json::json!({ "error": self })
    }
}

impl fmt::Display for GlyphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for GlyphError {}

impl From<std::io::Error> for GlyphError {
    fn from(e: std::io::Error) -> Self {
        GlyphError::new(codes::IO_ERROR, e.to_string())
    }
}

impl From<serde_json::Error> for GlyphError {
    fn from(e: serde_json::Error) -> Self {
        GlyphError::new(codes::INVALID_PARAMETER, e.to_string())
    }
}

// ---- Constructors for the documented limits and messages -------------------

impl GlyphError {
    /// Image over the 200 MB hard ceiling: refused before decode.
    pub fn media_hard_ceiling(bytes: u64) -> Self {
        GlyphError::new(
            codes::MEDIA_HARD_CEILING,
            "That file is over 200 MB, the hard ceiling. It was refused before decoding.",
        )
        .with_details(serde_json::json!({ "bytes": bytes, "maxBytes": 200u64 * 1024 * 1024 }))
    }

    /// Decoded image over 40 MB or 25 megapixels.
    pub fn image_too_large(bytes: u64, pixels: u64, width: u32, height: u32) -> Self {
        GlyphError::new(
            codes::MEDIA_IMAGE_TOO_LARGE,
            "That image is too large to open. The limit is 40 MB and 25 megapixels.",
        )
        .with_details(serde_json::json!({
            "bytes": bytes, "maxBytes": 40u64 * 1024 * 1024,
            "pixels": pixels, "maxPixels": 25_000_000u64,
            "width": width, "height": height
        }))
    }

    pub fn video_too_large(bytes: u64) -> Self {
        GlyphError::new(
            codes::MEDIA_VIDEO_TOO_LARGE,
            "That video is too large to open. The limit is 150 MB.",
        )
        .with_details(serde_json::json!({ "bytes": bytes, "maxBytes": 150u64 * 1024 * 1024 }))
    }

    pub fn unsupported_format(detail: impl Into<String>) -> Self {
        GlyphError::new(
            codes::MEDIA_UNSUPPORTED_FORMAT,
            format!("That file type is not supported: {}", detail.into()),
        )
    }

    pub fn decode_failed(detail: impl Into<String>) -> Self {
        GlyphError::new(
            codes::MEDIA_DECODE_FAILED,
            format!("That file could not be decoded: {}", detail.into()),
        )
    }

    pub fn style_needs_pro(pro: bool) -> Self {
        let _ = pro;
        GlyphError::new(
            codes::STYLE_NEEDS_PRO,
            "This style needs Pro. The style is real and visible, but this account cannot render it yet.",
        )
    }

    pub fn recipe_malformed(detail: impl Into<String>) -> Self {
        GlyphError::new(
            codes::RECIPE_MALFORMED,
            "Recipe is malformed. The code may be truncated; copy the whole thing.",
        )
        .with_details(serde_json::json!({ "reason": detail.into() }))
    }

    pub fn recipe_needs_newer_version(found: u64) -> Self {
        GlyphError::new(
            codes::RECIPE_NEEDS_NEWER_VERSION,
            "This recipe needs a newer version of GLYPH.",
        )
        .with_details(
            serde_json::json!({ "version": found, "supported": crate::state::RECIPE_VERSION }),
        )
    }

    pub fn unknown_parameter(key: &str) -> Self {
        GlyphError::new(
            codes::UNKNOWN_PARAMETER,
            format!("Unknown setting `{key}`. Unknown keys are rejected rather than ignored."),
        )
        .with_details(serde_json::json!({ "key": key }))
    }

    pub fn invalid_parameter(key: &str, reason: impl Into<String>) -> Self {
        GlyphError::new(
            codes::INVALID_PARAMETER,
            format!("Invalid value for `{key}`: {}", reason.into()),
        )
        .with_details(serde_json::json!({ "key": key }))
    }

    pub fn export_source_too_large(width: u32, height: u32) -> Self {
        GlyphError::new(
            codes::EXPORT_SOURCE_TOO_LARGE,
            "The source does not fit the export ceiling even at 1x, so the export was refused rather than written broken.",
        )
        .with_details(serde_json::json!({ "width": width, "height": height }))
    }

    pub fn export_frame_limit(frames: u64, max: u64) -> Self {
        GlyphError::new(
            codes::EXPORT_FRAME_LIMIT,
            "This video is longer than the 9000-frame (5 minute) export limit. It still plays, but it cannot be exported.",
        )
        .with_details(serde_json::json!({ "frames": frames, "maxFrames": max }))
    }

    pub fn animation_floor() -> Self {
        GlyphError::new(
            codes::EXPORT_ANIMATION_FLOOR,
            "An animated export needs at least 2 frames. Pick a longer loop or a higher frame rate.",
        )
    }

    pub fn gen_sign_in_required() -> Self {
        GlyphError::new(codes::GEN_SIGN_IN_REQUIRED, "Sign in to generate.")
    }

    pub fn gen_out_of_credits(needed: u32, available: u32) -> Self {
        GlyphError::new(
            codes::GEN_OUT_OF_CREDITS,
            "Out of credits. The render was refused before the model was called, so nothing was charged.",
        )
        .with_details(serde_json::json!({ "needed": needed, "available": available }))
    }

    pub fn gen_rate_limited(retry_after_ms: u64) -> Self {
        GlyphError::new(
            codes::GEN_RATE_LIMITED,
            "Too many generations in a row. Wait a moment. Nothing was charged.",
        )
        .with_details(
            serde_json::json!({ "retryAfterMs": retry_after_ms, "limit": 10, "windowSeconds": 60 }),
        )
    }

    pub fn storage(detail: impl Into<String>) -> Self {
        GlyphError::new(codes::STORAGE_ERROR, detail.into())
    }

    pub fn unsupported(detail: impl Into<String>) -> Self {
        GlyphError::new(codes::UNSUPPORTED, detail.into())
    }
}

/// Partial-success notice: a Pro style in a recipe fell back to the free default.
pub fn pro_fallback_notice() -> &'static str {
    "That look uses a Pro style, showing the free style instead. The rest of the recipe still applied."
}

/// Notice returned when an export scale had to shrink to fit a device ceiling.
pub fn scale_reduced_notice(requested: u32, granted: u32, width: u32, height: u32) -> String {
    format!(
        "Export scale reduced from {requested}x to {granted}x ({width}x{height}) to fit the encoder ceiling."
    )
}

pub fn scale_reduced_json(
    requested: u32,
    granted: u32,
    width: u32,
    height: u32,
) -> serde_json::Value {
    serde_json::json!({
        "code": "export_scale_reduced",
        "requested": requested, "granted": granted, "width": width, "height": height,
        "message": scale_reduced_notice(requested, granted, width, height)
    })
}

pub fn alpha_removed_notice(format: &str) -> String {
    format!("{format} has no alpha channel, so the transparent backdrop was filled.")
}
