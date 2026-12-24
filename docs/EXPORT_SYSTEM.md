# Export system

`crates/glyph-export` renders and encodes stills, animated GIF and video. Every export re-renders through `glyph_render::pipeline::render`, so it matches the Studio preview and honours source crop/rotation/flip, effects, grade and text.

## Formats

| Format | Enum | id / extension | Notes |
|---|---|---|---|
| PNG | `Format::Png` | `png` / `png` | Lossless, RGBA. |
| JPEG | `Format::Jpeg` | `jpeg` / `jpg` | Quality 1–100; rejects `transparent`. |
| WebP | `Format::Webp` | `webp` / `webp` | Lossy quality 1–100. |
| BMP | `Format::Bmp` | `bmp` / `bmp` | Lossless. |
| TIFF | `Format::Tiff` | `tiff` / `tif` | Lossless. |
| GIF | `Format::Gif` | `gif` / `gif` | Animated; `gif` crate encoder; `loop_on` sets infinite or play-once. |
| MP4 | `Format::Mp4` | `mp4` / `mp4` | H.264 (`libx264`, `yuv420p`) through FFmpeg; optional AAC audio. |
| WebM | `Format::Webm` | `webm` / `webm` | VP9 (`libvpx-vp9`, `yuv420p`) through FFmpeg. |

Helpers on `Format`: `from_id("png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff" | "gif" | "mp4" | "webm")`, `id()`, `extension()`, `is_video()` (GIF, MP4, WebM) and `keeps_alpha()` (PNG, WebP, GIF). `available_formats()` returns `(id, available, label)` rows, where `available` is false for MP4/WebM when `ffmpeg_path()` finds no FFmpeg; the Export sheet uses it to disable those buttons.

## ExportOptions

```rust
pub struct ExportOptions {
    pub format: Format,
    pub scale: f32,                    // 1.0 ..= 4.0 relative to the source size
    pub fps: f32,                      // (0, 120]
    pub duration_s: f32,               // > 0; animated duration
    pub loop_on: bool,                 // GIF looping
    pub quality: u8,                   // JPEG/WebP quality 1-100
    pub transparent: bool,             // PNG alpha background
    pub audio_source: Option<PathBuf>, // MP4 only: audio extracted from this file
    pub crop: Crop,                    // crop + rotation + flip applied before rendering
}
```

`Default` is PNG, scale 1.0, 24 fps, 2.0 s, looping, quality 90, opaque, no audio, identity crop. The struct is `serde` with camelCase names, so it is shared with the project document and UI.

`validate_options(&ExportOptions)` returns:
- `invalid_parameter` for an invalid crop, scale outside 1–4, fps outside (0, 120], non-positive duration, or JPEG with `transparent`;
- `export_frame_limit` when `round(duration_s * fps) > MAX_VIDEO_EXPORT_FRAMES` (9000) for a video format.

FFmpeg is checked when encoding starts, not in `validate_options`: `export_video` calls `require_ffmpeg()` and returns `media_ffmpeg_missing` if it is absent.

## Entry points (`crates/glyph-export/src/lib.rs`)

| Function | Output |
|---|---|
| `validate_options(&opts)` | `GlyphResult<()>` |
| `output_size(src_w, src_h, scale)` | rounded, min 1, scaled dimensions |
| `render_frame(src, state, post, grade, text, scale, frame, time, animate, allow_pro, crop)` | one `Bitmap`: nearest-neighbour upscaled source fed to the pipeline with crop, effects, grade and text |
| `export_still(src, state, post, grade, text, opts, progress, cancel)` | encoded bytes for PNG/JPEG/WebP/BMP/TIFF (via `glyph_media::encode_still`) |
| `export_gif(src, state, post, grade, text, opts, progress, cancel)` | animated GIF bytes; frame count = `round(duration_s * fps)`, encode progress reported per frame |
| `export_video(src, state, post, grade, text, opts, progress, cancel)` | MP4/WebM bytes; raw RGBA frames piped into FFmpeg; even dimensions enforced; `audio_source` (MP4 only) is converted to PCM WAV and muxed with `-c:a aac -shortest` |
| `export(src, state, post, grade, text, opts, progress, cancel)` | dispatches to the three above |
| `save_to_file(path, bytes)` | creates parent directories, writes bytes to `path` as given (it does not add an extension) |

`Progress { done, total, phase }` with phase strings `"rendering"`, `"done"`, `"encoding gif"`, `"encoding video"`. `CancelToken` stops between frames; cancellation returns `export_encode_failed` with message "export cancelled", which the app maps to `ExportState::Cancelled`.

## Output dimensions and limits

- Still: `output_size(src_w, src_h, scale)`; the larger side must be ≤ `MAX_STILL_DIM` (16384), else `export_source_too_large`. The scaled source is then cropped/rotated by the pipeline, so the final size follows the crop.
- Animated: same scaling; dimension ceiling is 8192 in `render_frame`.
- GIF: output width and height must be ≤ `MAX_GIF_DIM` (2048) and width × height ≤ `MAX_GIF_PIXELS` (4,000,000), else `export_gif_limit`.
- Video: frame count ≤ `MAX_VIDEO_EXPORT_FRAMES` (9000), else `export_frame_limit`; output rounded up to even width/height for H.264.
- Encode failures return `export_encode_failed`; FFmpeg lookup/exit failures return `media_ffmpeg_failed`.
- The full limit table is in `docs/MEDIA_ENGINE.md`; error codes are in `docs/LIMITS_AND_ERRORS.md`.

## In the app

- `App::start_export(opts, dest)` (in `crates/glyph-gpui-bridge/src/app.rs`): copies `self.doc.crop` into `opts.crop`, calls `validate_options`, fails with `export_source_too_large` ("import an image before exporting") when no source is loaded and `invalid_parameter` ("an export is already running") when one is running, then renders and encodes on a worker thread.
- `App::poll_export()` collects the finished result and saves it via `save_to_file`; `App::cancel_export()` flips the token.
- `ExportState` variants: `Idle`, `Running { progress, cancel, out, started, result }`, `Done { path, bytes, elapsed_ms }`, `Failed { code, message }`, `Cancelled`. On success the app shows a toast "Exported <path>".
- The Export sheet (`Dialog::ExportSheet`, rendered in `apps/glyph-desktop/src/overlays.rs`) lets the user choose format, scale, fps, duration, quality, loop, transparency, audio and destination; format buttons for unsupported-by-FFmpeg video formats are disabled when FFmpeg is missing. When the destination path has a known extension the dialog adopts that format.
- Headless smoke: `glyph --image card.png --export out.png` prints `GLYPH_SMOKE_EXPORT_OK path=... bytes=...` and exits 0.

## Verification

- `tests/suite/tests/export.rs` (6 tests): `option_validation`, `dimensions_and_scaled_render`, `still_exports_for_every_format` (encode and decode back PNG/JPEG/WebP/BMP/TIFF), `cancel_token_stops_export`, `gif_export_and_limits`, `mp4_export_and_audio_mux` (exports an MP4 with an audio track and probes it with FFmpeg).
- `scripts/verify-windows.ps1` exports a PNG through the smoke path and checks the file is larger than 1 KB.
