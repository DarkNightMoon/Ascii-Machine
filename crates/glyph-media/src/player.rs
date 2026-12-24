//! Video playback state machine and bounded frame cache.

use crate::video::{decode_frame, VideoInfo};
use glyph_core::{codes, Bitmap, GlyphError, GlyphResult};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const DEFAULT_CACHE_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Playback {
    pub info: VideoInfo,
    pub time: f64,
    pub playing: bool,
    pub speed: f32,
    pub loop_on: bool,
}

impl Playback {
    pub fn new(info: VideoInfo) -> Self {
        Self {
            info,
            time: 0.0,
            playing: false,
            speed: 1.0,
            loop_on: true,
        }
    }
    pub fn duration(&self) -> f64 {
        self.info.duration
    }
    pub fn current_frame(&self) -> u32 {
        self.info.frame_at(self.time)
    }
    pub fn play(&mut self) {
        if self.time >= self.duration() - 1e-3 {
            self.time = 0.0;
        }
        self.playing = true;
    }
    pub fn pause(&mut self) {
        self.playing = false;
    }
    pub fn toggle(&mut self) {
        if self.playing {
            self.pause();
        } else {
            self.play();
        }
    }
    /// Stop: pause and return to the start.
    pub fn stop(&mut self) {
        self.playing = false;
        self.time = 0.0;
    }
    pub fn seek(&mut self, t: f64) {
        self.time = t.clamp(0.0, (self.duration() - 1e-4).max(0.0));
    }
    pub fn seek_frame(&mut self, frame: u32) {
        let max = self.info.frame_count().saturating_sub(1);
        self.time = self.info.time_of_frame(frame.min(max));
    }
    pub fn step(&mut self, delta: i32) {
        self.playing = false;
        let cur = self.current_frame() as i32;
        let max = self.info.frame_count().saturating_sub(1) as i32;
        let next = (cur + delta).clamp(0, max.max(0)) as u32;
        self.seek_frame(next);
    }
    pub fn set_speed(&mut self, speed: f32) -> GlyphResult<()> {
        if !(speed.is_finite() && (0.25..=4.0).contains(&speed)) {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "playback speed must be between 0.25 and 4",
            ));
        }
        self.speed = speed;
        Ok(())
    }
    /// Advance by wall-clock `dt` seconds. Returns true when the current frame
    /// index changed and the preview needs a new decode.
    pub fn advance(&mut self, dt: f64) -> bool {
        if !self.playing || self.duration() <= 0.0 {
            return false;
        }
        let before = self.current_frame();
        let mut t = self.time + dt.max(0.0) * self.speed as f64;
        let dur = self.duration();
        if t >= dur {
            if self.loop_on {
                t %= dur;
            } else {
                t = (dur - 1e-4).max(0.0);
                self.playing = false;
            }
        }
        self.time = t;
        self.current_frame() != before
    }
    /// Frame timestamps (seconds) for the export timeline over `duration_s`.
    pub fn timeline_frames(&self, duration_s: f64, fps: f32) -> Vec<f64> {
        let n = ((duration_s * fps as f64).round() as u32).max(1);
        (0..n).map(|i| (i as f64) / fps as f64).collect()
    }
}

/// Least-recently-used frame cache with a byte budget.
pub struct FrameCache {
    frames: HashMap<u32, Arc<Bitmap>>,
    order: VecDeque<u32>,
    bytes: usize,
    budget: usize,
}

impl FrameCache {
    pub fn new(budget: usize) -> Self {
        Self {
            frames: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            budget: budget.max(1),
        }
    }
    pub fn len(&self) -> usize {
        self.frames.len()
    }
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn get(&mut self, frame: u32) -> Option<Arc<Bitmap>> {
        if let Some(f) = self.frames.get(&frame).cloned() {
            self.order.retain(|f| *f != frame);
            self.order.push_back(frame);
            Some(f)
        } else {
            None
        }
    }
    pub fn insert(&mut self, frame: u32, bmp: Arc<Bitmap>) -> GlyphResult<()> {
        let size = bmp.data.len();
        if size > self.budget {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "frame is larger than the cache budget",
            ));
        }
        if self.frames.contains_key(&frame) {
            return Ok(());
        }
        while self.bytes + size > self.budget {
            if let Some(old) = self.order.pop_front() {
                if let Some(f) = self.frames.remove(&old) {
                    self.bytes -= f.data.len();
                }
            } else {
                break;
            }
        }
        self.bytes += size;
        self.frames.insert(frame, bmp);
        self.order.push_back(frame);
        Ok(())
    }
    pub fn clear(&mut self) {
        self.frames.clear();
        self.order.clear();
        self.bytes = 0;
    }
}

/// A video source with playback state and frame caching.
pub struct VideoSource {
    pub path: PathBuf,
    pub playback: Playback,
    pub cache: FrameCache,
}

impl VideoSource {
    pub fn open(path: &Path) -> GlyphResult<Self> {
        let info = crate::video::probe(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            playback: Playback::new(info),
            cache: FrameCache::new(DEFAULT_CACHE_BYTES),
        })
    }

    pub fn info(&self) -> &VideoInfo {
        &self.playback.info
    }

    /// Decode (or return cached) frame `idx`.
    pub fn frame(&mut self, idx: u32) -> GlyphResult<Arc<Bitmap>> {
        if let Some(f) = self.cache.get(idx) {
            return Ok(f);
        }
        let t = self.playback.info.time_of_frame(idx);
        let bmp = Arc::new(decode_frame(&self.path, t)?);
        let _ = self.cache.insert(idx, bmp.clone());
        Ok(bmp)
    }

    pub fn current_frame(&mut self) -> GlyphResult<Arc<Bitmap>> {
        let idx = self.playback.current_frame();
        self.frame(idx)
    }

    /// Advance playback by `dt` and return the new frame when it changed.
    pub fn tick(&mut self, dt: f64) -> GlyphResult<Option<Arc<Bitmap>>> {
        if !self.playback.advance(dt) {
            return Ok(None);
        }
        Ok(Some(self.current_frame()?))
    }

    /// Decode every `step`-th frame for timeline thumbnails, returning frame
    /// indices and bitmaps.
    pub fn thumbnails(&mut self, count: usize) -> GlyphResult<Vec<(u32, Arc<Bitmap>)>> {
        let n = self.playback.info.frame_count();
        let count = count.max(1).min(n as usize);
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let idx = (i as u64 * (n as u64 - 1) / (count as u64 - 1).max(1)) as u32;
            out.push((idx, self.frame(idx)?));
        }
        Ok(out)
    }
}
