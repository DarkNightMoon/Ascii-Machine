//! Project persistence: `.glyphproj` model, container codec and file store.

pub mod codec;
pub mod model;
pub mod store;

pub use codec::{crc32, decode, encode};
pub use model::{
    Crop, Document, ExportConfig, FlowState, ProjectMeta, SourceRef, TimelineState, FORMAT, VERSION,
};
pub use store::{
    migrate, write_atomic, OpenOutcome, ProjectStore, RecentEntry, EXT as PROJECT_EXT,
};
