//! Video probing and frame decoding through the bundled FFmpeg binary.

use crate::image_io;
use crate::limits;
use glyph_core::{codes, Bitmap, GlyphError, GlyphResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub codec: String,
    pub sample_rate: u32,
    pub channels: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfo {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub duration: f64,
    pub frames: u32,
    pub video_codec: String,
    pub pixel_format: String,
    pub audio: Option<AudioInfo>,
    pub size_bytes: u64,
    pub rotation: i32,
}

impl VideoInfo {
    pub fn frame_count(&self) -> u32 {
        ((self.duration * self.fps as f64).round() as u32).max(1)
    }
    pub fn time_of_frame(&self, idx: u32) -> f64 {
        (idx as f64 / self.fps.max(1.0) as f64).min((self.duration - 1e-4).max(0.0))
    }
    pub fn frame_at(&self, t: f64) -> u32 {
        ((t.max(0.0) * self.fps as f64).floor() as u32).min(self.frame_count().saturating_sub(1))
    }
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }
}

/// Locate FFmpeg: `GLYPH_FFMPEG`, the bundled `.tools/ffmpeg/bin` copy next to
/// the working directory or executable, then `PATH`.
pub fn ffmpeg_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("GLYPH_FFMPEG") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(".tools/ffmpeg/bin").join(exe));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join(".tools/ffmpeg/bin").join(exe));
        }
    }
    if let Ok(me) = std::env::current_exe() {
        let mut dir = me.parent().map(|p| p.to_path_buf());
        for _ in 0..12 {
            if let Some(d) = dir {
                candidates.push(d.join(".tools/ffmpeg/bin").join(exe));
                candidates.push(d.join("ffmpeg").join(exe));
                dir = d.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
    }
    if let Some(c) = candidates.into_iter().find(|c| c.is_file()) {
        return Some(c);
    }
    let ok = Command::new(exe)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    ok.then(|| PathBuf::from(exe))
}

pub fn require_ffmpeg() -> GlyphResult<PathBuf> {
    ffmpeg_path().ok_or_else(|| {
        GlyphError::new(
            codes::MEDIA_FFMPEG_MISSING,
            "FFmpeg was not found; set GLYPH_FFMPEG or place it in .tools/ffmpeg/bin",
        )
    })
}

/// Validate a video file before loading (extension and the 150 MB cap).
pub fn validate_video_file(path: &Path) -> GlyphResult<u64> {
    if !limits::is_video_path(&path.to_string_lossy()) {
        return Err(GlyphError::new(
            codes::MEDIA_UNSUPPORTED_FORMAT,
            format!("{} is not a supported video format", path.display()),
        ));
    }
    let meta = std::fs::metadata(path)
        .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
    if meta.len() > limits::MAX_VIDEO_BYTES {
        return Err(GlyphError::new(
            codes::MEDIA_VIDEO_TOO_LARGE,
            format!(
                "video is {:.1} MB; the limit is {} MB",
                meta.len() as f64 / 1048576.0,
                limits::MAX_VIDEO_BYTES / 1048576
            ),
        ));
    }
    Ok(meta.len())
}

fn parse_hms(s: &str) -> Option<f64> {
    let mut parts = s.trim().split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn parse_rate(s: &str) -> Option<f32> {
    if let Some((a, b)) = s.split_once('/') {
        let a: f32 = a.parse().ok()?;
        let b: f32 = b.parse().ok()?;
        if b > 0.0 && a > 0.0 {
            return Some(a / b);
        }
        return None;
    }
    s.parse().ok()
}

/// Parse the stderr text produced by `ffmpeg -i <file>`.
pub fn parse_ffmpeg_stdout(stderr: &str, size_bytes: u64, path: &str) -> GlyphResult<VideoInfo> {
    let mut duration = None;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = 0f32;
    let mut video_codec = String::new();
    let mut pixel_format = String::new();
    let mut rotation = 0i32;
    let mut audio: Option<AudioInfo> = None;
    for line in stderr.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("Duration:") {
            if let Some(first) = rest.trim().split(',').next() {
                duration = parse_hms(first);
            }
        }
        if l.contains("Stream #") && l.contains(": Video:") {
            let after = l.split(": Video:").nth(1).unwrap_or("").trim();
            let toks: Vec<&str> = after.split([',', ' ']).filter(|t| !t.is_empty()).collect();
            if let Some(c) = toks.first() {
                video_codec = c.to_string();
            }
            for t in &toks {
                if t.contains('x')
                    && t.chars()
                        .next()
                        .map(|c| c.is_ascii_digit())
                        .unwrap_or(false)
                {
                    if let Some((w, h)) = t.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                            if w >= 16 && h >= 16 && width == 0 {
                                width = w;
                                height = h;
                            }
                        }
                    }
                }
            }
            if let Some(i) = toks.iter().position(|t| *t == "fps") {
                if i > 0 {
                    if let Some(f) = parse_rate(toks[i - 1]) {
                        fps = f;
                    }
                }
            }
            if let Some(i) = toks.iter().position(|t| *t == "tbr" || *t == "tbn") {
                if fps == 0.0 && i > 0 {
                    if let Some(f) = parse_rate(toks[i - 1]) {
                        fps = f;
                    }
                }
            }
            // Pixel formats: a token containing 4:2:0/4:4:4 or named planar format.
            if pixel_format.is_empty() {
                if let Some(pf) = toks.iter().find(|t| {
                    t.contains("420")
                        || t.contains("422")
                        || t.contains("444")
                        || t.contains("rgb")
                        || t.contains("gray")
                        || t.contains("pal8")
                }) {
                    pixel_format = pf.to_string();
                }
            }
        }
        if l.contains("Stream #") && l.contains(": Audio:") {
            let after = l.split(": Audio:").nth(1).unwrap_or("").trim();
            let codec = after
                .split([',', ' '])
                .next()
                .unwrap_or("unknown")
                .to_string();
            let sample_rate = after
                .split([' ', ','])
                .zip(after.split([' ', ',']).skip(1))
                .find(|(_, b)| b.starts_with("Hz"))
                .and_then(|(a, _)| a.parse().ok())
                .unwrap_or(0);
            let channels = if after.contains("mono") {
                1
            } else if after.contains("stereo") {
                2
            } else if let Some(i) = after.find("5.1") {
                let _ = i;
                6
            } else {
                0
            };
            audio = Some(AudioInfo {
                codec,
                sample_rate,
                channels,
            });
        }
        if l.contains("rotation of ") {
            if let Some(r) = l
                .split("rotation of ")
                .nth(1)
                .and_then(|r| r.split_whitespace().next())
                .and_then(|r| r.parse::<i32>().ok())
            {
                rotation = r;
            }
        }
    }
    let duration = duration.ok_or_else(|| {
        GlyphError::new(
            codes::MEDIA_DECODE_FAILED,
            format!(
                "could not read video duration from {}",
                stderr.lines().take(3).collect::<Vec<_>>().join(" / ")
            ),
        )
    })?;
    if width == 0 || height == 0 {
        return Err(GlyphError::new(
            codes::MEDIA_CODEC_UNSUPPORTED,
            "no supported video stream found",
        ));
    }
    if fps <= 0.0 {
        fps = 30.0;
    }
    Ok(VideoInfo {
        path: path.to_string(),
        width,
        height,
        fps,
        duration,
        frames: ((duration * fps as f64).round() as u32).max(1),
        video_codec,
        pixel_format,
        audio,
        size_bytes,
        rotation,
    })
}

/// Probe a video file for stream metadata.
pub fn probe(path: &Path) -> GlyphResult<VideoInfo> {
    let size = validate_video_file(path)?;
    let ff = require_ffmpeg()?;
    let out = Command::new(&ff)
        .arg("-hide_banner")
        .arg("-i")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            GlyphError::new(
                codes::MEDIA_FFMPEG_FAILED,
                format!("could not start FFmpeg: {e}"),
            )
        })?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    parse_ffmpeg_stdout(&stderr, size, &path.to_string_lossy())
}

/// Decode the frame at `time_s` to a bitmap via an FFmpeg PNG pipe.
pub fn decode_frame(path: &Path, time_s: f64) -> GlyphResult<Bitmap> {
    let ff = require_ffmpeg()?;
    let t = format!("{:.6}", time_s.max(0.0));
    let out = Command::new(&ff)
        .args(["-hide_banner", "-loglevel", "error", "-ss", &t, "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            GlyphError::new(
                codes::MEDIA_FFMPEG_FAILED,
                format!("could not start FFmpeg: {e}"),
            )
        })?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(GlyphError::new(
            codes::MEDIA_DECODE_FAILED,
            format!(
                "FFmpeg could not decode frame at {t}s: {}",
                String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .last()
                    .unwrap_or("no output")
            ),
        ));
    }
    image_io::decode_png(&out.stdout)
}

/// Number of frames in a source for animation export: source fps for videos,
/// capped at 30fps for stills.
pub fn effective_fps(source_fps: Option<f32>, requested: f32) -> f32 {
    match source_fps {
        Some(f) if f > 0.0 => requested.min(f),
        _ => requested.min(30.0),
    }
}
