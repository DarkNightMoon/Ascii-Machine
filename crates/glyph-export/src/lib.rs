//! Export system: still images (PNG, JPEG, WebP, BMP, TIFF), animated GIF and
//! MP4 (through FFmpeg), with 1-4x scaling, progress reporting and
//! cancellation. Rendering goes through the same pipeline as Studio.

use glyph_core::{clamp_u8, codes, Bitmap, Crop, GlyphError, GlyphResult, State};
use glyph_effects::grade::Grade;
use glyph_effects::grade::TextLayer;
use glyph_effects::PostFx;
use glyph_render::pipeline::{self, PipelineInput};
use glyph_render::RenderOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpeg,
    Webp,
    Bmp,
    Tiff,
    Gif,
    Mp4,
    Webm,
}

impl Format {
    pub fn id(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpeg",
            Format::Webp => "webp",
            Format::Bmp => "bmp",
            Format::Tiff => "tiff",
            Format::Gif => "gif",
            Format::Mp4 => "mp4",
            Format::Webm => "webm",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Tiff => "tif",
            Format::Webm => "webm",
            other => other.id(),
        }
    }
    pub fn from_id(s: &str) -> Option<Format> {
        match s.to_ascii_lowercase().as_str() {
            "png" => Some(Format::Png),
            "jpg" | "jpeg" => Some(Format::Jpeg),
            "webp" => Some(Format::Webp),
            "bmp" => Some(Format::Bmp),
            "tif" | "tiff" => Some(Format::Tiff),
            "gif" => Some(Format::Gif),
            "mp4" => Some(Format::Mp4),
            "webm" => Some(Format::Webm),
            _ => None,
        }
    }
    pub fn is_video(self) -> bool {
        matches!(self, Format::Gif | Format::Mp4 | Format::Webm)
    }
    pub fn keeps_alpha(self) -> bool {
        matches!(self, Format::Png | Format::Webp | Format::Gif)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: Format,
    /// 1x to 4x relative to the source size.
    pub scale: f32,
    pub fps: f32,
    pub duration_s: f32,
    pub loop_on: bool,
    /// JPEG/WebP quality 1-100.
    pub quality: u8,
    pub transparent: bool,
    /// Optional audio track copied from a source video (MP4 only).
    pub audio_source: Option<PathBuf>,
    /// Source crop, rotation and flip applied before rendering.
    pub crop: Crop,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            format: Format::Png,
            scale: 1.0,
            fps: 24.0,
            duration_s: 2.0,
            loop_on: true,
            quality: 90,
            transparent: false,
            audio_source: None,
            crop: Crop::default(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub phase: &'static str,
}

/// Cooperative cancellation shared with the UI.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl std::fmt::Debug for CancelToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("CancelToken")
            .field(&self.is_cancelled())
            .finish()
    }
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Validate options before work starts.
pub fn validate_options(opts: &ExportOptions) -> GlyphResult<()> {
    if let Err(msg) = opts.crop.validate() {
        return Err(GlyphError::new(codes::INVALID_PARAMETER, msg));
    }
    if !(1.0..=4.0).contains(&opts.scale) {
        return Err(GlyphError::new(
            codes::INVALID_PARAMETER,
            "scale must be between 1 and 4",
        ));
    }
    if opts.fps <= 0.0 || opts.fps > 120.0 {
        return Err(GlyphError::new(
            codes::INVALID_PARAMETER,
            "fps must be between 1 and 120",
        ));
    }
    if opts.duration_s <= 0.0 {
        return Err(GlyphError::new(
            codes::INVALID_PARAMETER,
            "duration must be positive",
        ));
    }
    if opts.format == Format::Jpeg && opts.transparent {
        return Err(GlyphError::new(
            codes::INVALID_PARAMETER,
            "JPEG does not support transparency",
        ));
    }
    if opts.format.is_video() {
        let frames = (opts.duration_s * opts.fps).round() as u32;
        if frames > glyph_media::MAX_VIDEO_EXPORT_FRAMES {
            return Err(GlyphError::new(
                codes::EXPORT_FRAME_LIMIT,
                format!(
                    "{frames} frames exceeds the {} frame export limit",
                    glyph_media::MAX_VIDEO_EXPORT_FRAMES
                ),
            ));
        }
    }
    Ok(())
}

/// All exportable formats with whether they are available in this build.
pub fn available_formats() -> Vec<(&'static str, bool, &'static str)> {
    let ff = glyph_media::ffmpeg_path().is_some();
    vec![
        ("png", true, "PNG still, lossless with alpha"),
        ("jpeg", true, "JPEG still"),
        ("webp", true, "WebP still"),
        ("bmp", true, "BMP still"),
        ("tiff", true, "TIFF still"),
        ("gif", true, "Animated GIF"),
        ("mp4", ff, "MP4 video (H.264, needs FFmpeg)"),
        ("webm", ff, "WebM video (VP9, needs FFmpeg)"),
    ]
}

fn resize_nearest(src: &Bitmap, w: u32, h: u32) -> Bitmap {
    let mut out = Bitmap::new(w, h, [0, 0, 0, 255]);
    let (sx, sy) = (src.width as f32 / w as f32, src.height as f32 / h as f32);
    for y in 0..h {
        for x in 0..w {
            out.set(
                x as i32,
                y as i32,
                src.get_clamped(
                    ((x as f32 + 0.5) * sx) as i32,
                    ((y as f32 + 0.5) * sy) as i32,
                ),
            );
        }
    }
    out
}

/// Effective output size for a source and scale.
pub fn output_size(src_w: u32, src_h: u32, scale: f32) -> (u32, u32) {
    (
        ((src_w as f32 * scale).round() as u32).max(1),
        ((src_h as f32 * scale).round() as u32).max(1),
    )
}

/// Render one frame at the export scale.
#[allow(clippy::too_many_arguments)]
pub fn render_frame(
    src: &Bitmap,
    state: &State,
    post: &PostFx,
    grade: &Grade,
    text: Option<&TextLayer>,
    scale: f32,
    frame: u64,
    time: f64,
    animate: bool,
    allow_pro: bool,
    crop: &Crop,
) -> GlyphResult<Bitmap> {
    let (w, h) = output_size(src.width, src.height, scale);
    let limit = if animate {
        8192
    } else {
        glyph_media::MAX_STILL_DIM
    };
    if w > limit || h > limit {
        return Err(GlyphError::new(
            codes::EXPORT_SOURCE_TOO_LARGE,
            format!("output {w}x{h} exceeds the {limit}px ceiling"),
        ));
    }
    // Upscale the source first so glyph cells stay the same relative size and
    // the export is a true re-render, not an upscaled bitmap.
    let scaled = if (scale - 1.0).abs() > 1e-3 {
        resize_nearest(src, w, h)
    } else {
        src.clone()
    };
    let opts = RenderOptions {
        frame,
        time,
        animate,
        allow_pro,
    };
    pipeline::render(
        &scaled,
        &PipelineInput::new(state, post, grade)
            .with_text(text)
            .with_crop(*crop)
            .with_options(opts),
    )
}

/// Render and encode a still image.
#[allow(clippy::too_many_arguments)]
pub fn export_still(
    src: &Bitmap,
    state: &State,
    post: &PostFx,
    grade: &Grade,
    text: Option<&TextLayer>,
    opts: &ExportOptions,
    progress: &mut dyn FnMut(Progress),
    cancel: &CancelToken,
) -> GlyphResult<Vec<u8>> {
    validate_options(opts)?;
    if opts.format.is_video() {
        return Err(GlyphError::new(
            codes::INVALID_PARAMETER,
            "export_still cannot encode a video format",
        ));
    }
    progress(Progress {
        done: 0,
        total: 1,
        phase: "rendering",
    });
    if cancel.is_cancelled() {
        return Err(GlyphError::new(
            codes::EXPORT_ENCODE_FAILED,
            "export cancelled",
        ));
    }
    let bmp = render_frame(
        src, state, post, grade, text, opts.scale, 0, 0.0, false, true, &opts.crop,
    )?;
    if !opts.transparent && opts.format != Format::Png && opts.format != Format::Webp {
        // opaque formats are fine as-is
    }
    let bytes = if opts.format == Format::Png && opts.transparent {
        glyph_media::encode_png(&bmp, None)?
    } else {
        glyph_media::encode_still(&bmp, opts.format.id(), opts.quality)?
    };
    progress(Progress {
        done: 1,
        total: 1,
        phase: "done",
    });
    Ok(bytes)
}

fn flatten(bmp: &Bitmap, bg: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bmp.data.len());
    for px in bmp.data.chunks_exact(4) {
        let a = px[3] as f32 / 255.0;
        for i in 0..4 {
            out.push(clamp_u8(bg[i] as f32 * (1.0 - a) + px[i] as f32 * a));
        }
    }
    out
}

/// Encode an animated GIF. Capped at 2048px and 4 megapixels per GIF limits.
#[allow(clippy::too_many_arguments)]
pub fn export_gif(
    src: &Bitmap,
    state: &State,
    post: &PostFx,
    grade: &Grade,
    text: Option<&TextLayer>,
    opts: &ExportOptions,
    progress: &mut dyn FnMut(Progress),
    cancel: &CancelToken,
) -> GlyphResult<Vec<u8>> {
    validate_options(opts)?;
    let (w, h) = output_size(src.width, src.height, opts.scale);
    if w > glyph_media::MAX_GIF_DIM
        || h > glyph_media::MAX_GIF_DIM
        || (w as u64 * h as u64) > glyph_media::MAX_GIF_PIXELS
    {
        return Err(GlyphError::new(
            codes::EXPORT_GIF_LIMIT,
            format!(
                "GIF output {w}x{h} exceeds the {}px / {} megapixel GIF limit",
                glyph_media::MAX_GIF_DIM,
                glyph_media::MAX_GIF_PIXELS / 1_000_000
            ),
        ));
    }
    let total = ((opts.duration_s * opts.fps).round() as u32).max(1);
    let delay_ms = ((100.0 / opts.fps).round() as u16).max(2);
    let mut out = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut out, w as u16, h as u16, &[])
            .map_err(|e| GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("GIF: {e}")))?;
        enc.set_repeat(if opts.loop_on {
            gif::Repeat::Infinite
        } else {
            gif::Repeat::Finite(0)
        })
        .map_err(|e| GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("GIF: {e}")))?;
        for i in 0..total {
            if cancel.is_cancelled() {
                return Err(GlyphError::new(
                    codes::EXPORT_ENCODE_FAILED,
                    "export cancelled",
                ));
            }
            let t = i as f64 / opts.fps as f64;
            let bmp = render_frame(
                src, state, post, grade, text, opts.scale, i as u64, t, true, true, &opts.crop,
            )?;
            let mut rgba = flatten(&bmp, [0, 0, 0, 255]);
            let mut frame = gif::Frame::from_rgba_speed(w as u16, h as u16, &mut rgba, 10);
            frame.delay = delay_ms;
            frame.dispose = gif::DisposalMethod::Background;
            enc.write_frame(&frame).map_err(|e| {
                GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("GIF frame {i}: {e}"))
            })?;
            progress(Progress {
                done: i + 1,
                total,
                phase: "encoding gif",
            });
        }
    }
    Ok(out)
}

fn next_temp_frame_path(dir: &Path, i: u32) -> PathBuf {
    dir.join(format!("glyph-frame-{i:05}.png"))
}

/// Encode an MP4 or WebM video through FFmpeg by piping rendered raw frames.
/// If `opts.audio_source` is set (MP4) the source audio is muxed in with
/// `-shortest`.
#[allow(clippy::too_many_arguments)]
pub fn export_video(
    src: &Bitmap,
    state: &State,
    post: &PostFx,
    grade: &Grade,
    text: Option<&TextLayer>,
    opts: &ExportOptions,
    progress: &mut dyn FnMut(Progress),
    cancel: &CancelToken,
) -> GlyphResult<Vec<u8>> {
    validate_options(opts)?;
    if !opts.format.is_video() || opts.format == Format::Gif {
        return Err(GlyphError::new(
            codes::INVALID_PARAMETER,
            "export_video needs mp4 or webm",
        ));
    }
    let ff = glyph_media::require_ffmpeg()?;
    let (w, h) = output_size(src.width, src.height, opts.scale);
    // H.264 needs even dimensions.
    let (w, h) = (w + (w % 2), h + (h % 2));
    let total = ((opts.duration_s * opts.fps).round() as u32).max(1);
    let tmp = std::env::temp_dir().join(format!("glyph-export-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))?;
    let out_path = tmp.join(format!("out.{}", opts.format.extension()));
    let wav = tmp.join("audio.wav");
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "-s".into(),
        format!("{w}x{h}"),
        "-r".into(),
        format!("{}", opts.fps),
        "-i".into(),
        "-".into(),
    ];
    if let Some(a) = &opts.audio_source {
        if opts.format == Format::Mp4 && a.is_file() {
            // Extract audio to WAV with FFmpeg so no codec guessing is needed.
            let st = Command::new(&ff)
                .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
                .arg(a)
                .args(["-vn", "-acodec", "pcm_s16le"])
                .arg(&wav)
                .stdin(Stdio::null())
                .status();
            if st.map(|s| s.success()).unwrap_or(false) && wav.is_file() {
                args.extend(["-i".into(), wav.to_string_lossy().to_string()]);
            }
        }
    }
    match opts.format {
        Format::Mp4 => args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "medium".into(),
            "-crf".into(),
            format!("{}", (30i32 - (opts.quality as i32 / 5)).clamp(16, 30)),
            "-pix_fmt".into(),
            "yuv420p".into(),
            "-movflags".into(),
            "+faststart".into(),
        ]),
        Format::Webm => args.extend([
            "-c:v".into(),
            "libvpx-vp9".into(),
            "-b:v".into(),
            "0".into(),
            "-crf".into(),
            format!("{}", (40i32 - (opts.quality as i32 / 4)).clamp(12, 48)),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ]),
        _ => {}
    }
    if args
        .iter()
        .any(|a| a == "-i" && args.iter().filter(|x| *x == "-i").count() > 1)
    {
        args.extend([
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "1:a:0".into(),
            "-c:a".into(),
            "aac".into(),
            "-shortest".into(),
        ]);
    }
    args.push(out_path.to_string_lossy().to_string());
    let mut child = Command::new(&ff)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            GlyphError::new(
                codes::MEDIA_FFMPEG_FAILED,
                format!("could not start FFmpeg: {e}"),
            )
        })?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| GlyphError::new(codes::MEDIA_FFMPEG_FAILED, "no encoder input"))?;
    let mut failure: Option<GlyphError> = None;
    for i in 0..total {
        if cancel.is_cancelled() {
            failure = Some(GlyphError::new(
                codes::EXPORT_ENCODE_FAILED,
                "export cancelled",
            ));
            break;
        }
        let t = i as f64 / opts.fps as f64;
        let bmp = match render_frame(
            src, state, post, grade, text, opts.scale, i as u64, t, true, true, &opts.crop,
        ) {
            Ok(b) => b,
            Err(e) => {
                failure = Some(e);
                break;
            }
        };
        let frame = if (bmp.width, bmp.height) != (w, h) {
            fill_even(&bmp, w, h)
        } else {
            bmp.data.clone()
        };
        if let Err(e) = stdin.write_all(&frame) {
            failure = Some(GlyphError::new(
                codes::EXPORT_ENCODE_FAILED,
                format!("encoder stopped early: {e}"),
            ));
            break;
        }
        progress(Progress {
            done: i + 1,
            total,
            phase: "encoding video",
        });
    }
    drop(stdin);
    let status = child
        .wait_with_output()
        .map_err(|e| GlyphError::new(codes::MEDIA_FFMPEG_FAILED, e.to_string()))?;
    let cleanup = |p: &Path| {
        let _ = std::fs::remove_file(p);
    };
    if let Some(e) = failure {
        cleanup(&out_path);
        cleanup(&wav);
        return Err(e);
    }
    if !status.status.success() {
        let err = String::from_utf8_lossy(&status.stderr)
            .lines()
            .last()
            .unwrap_or("unknown error")
            .to_string();
        cleanup(&out_path);
        cleanup(&wav);
        return Err(GlyphError::new(
            codes::EXPORT_ENCODE_FAILED,
            format!("FFmpeg failed: {err}"),
        ));
    }
    let bytes = std::fs::read(&out_path).map_err(|e| {
        GlyphError::new(
            codes::EXPORT_ENCODE_FAILED,
            format!("encoder produced no file: {e}"),
        )
    })?;
    cleanup(&out_path);
    cleanup(&wav);
    let _ = std::fs::remove_dir(&tmp);
    Ok(bytes)
}

fn fill_even(src: &Bitmap, w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..src.height.min(h) {
        let row = (y * w) as usize * 4;
        let srow = (y * src.width) as usize * 4;
        let n = (src.width.min(w) as usize) * 4;
        out[row..row + n].copy_from_slice(&src.data[srow..srow + n]);
    }
    out
}

/// Export to bytes in any format, dispatching still/GIF/video.
#[allow(clippy::too_many_arguments)]
pub fn export(
    src: &Bitmap,
    state: &State,
    post: &PostFx,
    grade: &Grade,
    text: Option<&TextLayer>,
    opts: &ExportOptions,
    progress: &mut dyn FnMut(Progress),
    cancel: &CancelToken,
) -> GlyphResult<Vec<u8>> {
    match opts.format {
        Format::Gif => export_gif(src, state, post, grade, text, opts, progress, cancel),
        f if f.is_video() => export_video(src, state, post, grade, text, opts, progress, cancel),
        _ => export_still(src, state, post, grade, text, opts, progress, cancel),
    }
}

/// Write the exported bytes to `path` (and append the extension if missing).
pub fn save_to_file(path: &Path, bytes: &[u8]) -> GlyphResult<PathBuf> {
    if let Some(p) = path.parent() {
        if !p.as_os_str().is_empty() {
            std::fs::create_dir_all(p)
                .map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))?;
        }
    }
    std::fs::write(path, bytes)
        .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
    Ok(path.to_path_buf())
}

#[allow(dead_code)]
fn _keep(i: &Path, f: fn(&Path, u32) -> PathBuf) {
    let _ = next_temp_frame_path(i, 0);
    let _ = f;
}
