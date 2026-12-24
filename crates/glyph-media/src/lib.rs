//! Media import: still images with documented limits and PNG recipe chunks,
//! and video probing, playback and frame decoding through FFmpeg.

pub mod image_io;
pub mod limits;
pub mod player;
pub mod video;

pub use image_io::{
    decode_image, decode_image_file, decode_png, encode_png, encode_still, image_info, png_recipe,
    DecodedImage, RECIPE_CHUNK_KEY,
};
pub use limits::{
    HARD_CEILING, MAX_GIF_DIM, MAX_GIF_PIXELS, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_STILL_DIM,
    MAX_VIDEO_BYTES, MAX_VIDEO_EXPORT_FRAMES,
};
pub use player::{FrameCache, Playback, VideoSource};
pub use video::{
    decode_frame, effective_fps, ffmpeg_path, parse_ffmpeg_stdout, probe, require_ffmpeg,
    validate_video_file, AudioInfo, VideoInfo,
};
