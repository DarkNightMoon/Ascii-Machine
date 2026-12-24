//! Generative engine: 171-preset catalogue integration, pluggable local
//! (ComfyUI) and remote providers, credits, rate limiting and history.

pub mod comfyui;
pub mod engine;
pub mod http;
pub mod ledger;
pub mod provider;

pub use comfyui::ComfyUi;
pub use engine::Generator;
pub use http::OpenAiCompatible;
pub use ledger::{
    HistoryEntry, Ledger, Plan, FREE_START_CREDITS, MAX_SOURCE_BYTES, RATE_LIMIT_COUNT,
    RATE_LIMIT_WINDOW_MS,
};
pub use provider::{
    dimensions_for, GenProgress, GenerateRequest, GeneratedImage, ImageProvider, ProviderStatus,
};
