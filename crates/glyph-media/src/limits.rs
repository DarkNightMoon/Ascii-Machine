//! Documented media limits.

pub const HARD_CEILING: u64 = 200 * 1024 * 1024;
pub const MAX_IMAGE_BYTES: usize = 40 * 1024 * 1024;
pub const MAX_IMAGE_PIXELS: u64 = 25_000_000;
pub const MAX_VIDEO_BYTES: u64 = 150 * 1024 * 1024;
pub const MAX_STILL_DIM: u32 = 16_384;
pub const MAX_GIF_DIM: u32 = 2048;
pub const MAX_GIF_PIXELS: u64 = 4_000_000;
pub const MAX_VIDEO_EXPORT_FRAMES: u32 = 9000;

pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "webm", "mkv", "avi", "m4v", "mpg", "mpeg", "ogv",
];

pub fn is_video_path(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    VIDEO_EXTENSIONS.contains(&ext.as_str())
}

pub fn is_image_path(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    IMAGE_EXTENSIONS.contains(&ext.as_str())
}
