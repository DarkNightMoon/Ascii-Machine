# Media engine

`crates/glyph-media` handles image decoding/encoding, FFmpeg-backed video, the playback clock and frame cache, and defines every numeric media limit. All functions return `GlyphResult<T>`; error codes are listed in `docs/LIMITS_AND_ERRORS.md`.

## Images (`image_io.rs`)

| Action | Function | Notes |
|---|---|---|
| Decode any supported image | `decode_image(bytes) -> DecodedImage` | PNG, JPEG, WebP, GIF, BMP, TIFF (`image::guess_format`). Returns `{ bitmap, format, recipe }`. |
| Decode from disk | `decode_image_file(path) -> DecodedImage` | Reads the file, then calls `decode_image`. |
| Decode PNG only | `decode_png(bytes) -> Bitmap` | Used for FFmpeg frame pipes and golden tests. |
| Read the embedded recipe | `png_recipe(bytes) -> Option<String>` | Reads a PNG `tEXt` chunk with keyword `glyph-recipe` (`RECIPE_CHUNK_KEY`). |
| Encode PNG | `encode_png(bitmap, Option<&str>) -> Vec<u8>` | Writes the recipe into a `tEXt` chunk when given. |
| Encode still | `encode_still(bitmap, format, quality) -> Vec<u8>` | `png`, `jpeg`/`jpg`, `webp`, `bmp`, `tiff`/`tif`. JPEG flattens alpha onto white and uses `quality` 1–100. |
| Info panel | `image_info(bytes) -> serde_json::Value` | `width`, `height`, `megapixels`, `color`, `bytes`. |

`DecodedImage { bitmap: Bitmap, format: String, recipe: Option<String> }`.

`decode_image` order of checks: file > `HARD_CEILING` (200 MiB) → `media_hard_ceiling`; unknown signature → `media_unsupported_format`; dimensions from the header > `MAX_IMAGE_PIXELS` (25 MP) → `media_image_too_large` (checked before allocating); full decode failure → `media_decode_failed`; byte length after decode > `MAX_IMAGE_BYTES` (40 MiB) → `media_image_too_large`. `encode_still` refuses bitmaps whose larger side exceeds `MAX_STILL_DIM` (16384) with `export_source_too_large` and unsupported format names with `export_format_unavailable`.

## Video (`video.rs`)

| Function | Purpose |
|---|---|
| `ffmpeg_path() -> Option<PathBuf>` | Discovery, first hit wins: `GLYPH_FFMPEG` env var (if it is a file); `.tools/ffmpeg/bin/ffmpeg(.exe)` under the current directory and its parent; walking up to 12 ancestor directories from the running executable, checking `.tools/ffmpeg/bin/ffmpeg(.exe)` and `ffmpeg/ffmpeg(.exe)` at each level (this covers the packaged layout where `ffmpeg/` sits next to `glyph.exe`); finally `ffmpeg` on `PATH` if `ffmpeg -version` succeeds. |
| `require_ffmpeg() -> GlyphResult<PathBuf>` | Same, or `media_ffmpeg_missing` with message "FFmpeg was not found; set GLYPH_FFMPEG or place it in .tools/ffmpeg/bin". |
| `validate_video_file(path) -> GlyphResult<u64>` | Checks the extension against `VIDEO_EXTENSIONS` (`mp4 mov webm mkv avi m4v mpg mpeg ogv`, else `media_unsupported_format`) and size ≤ `MAX_VIDEO_BYTES` (150 MiB, else `media_video_too_large`). Returns the byte size. |
| `probe(path) -> GlyphResult<VideoInfo>` | Runs `ffmpeg -hide_banner -i <path>` and parses stderr with `parse_ffmpeg_stdout`. |
| `parse_ffmpeg_stdout(stderr, size_bytes, path) -> GlyphResult<VideoInfo>` | Extracts the first video stream (width, height, fps via rational rates, codec, pixel format, rotation from display matrix), duration, optional audio stream (`AudioInfo { codec, sample_rate, channels }`), and frame count = `round(duration × fps)`. Missing video stream → `media_unsupported_format`; unknown codec → `media_codec_unsupported`. |
| `decode_frame(path, time_s) -> GlyphResult<Bitmap>` | `ffmpeg -ss <t> -i <path> -frames:v 1 -f image2pipe -vcodec png -` then `decode_png`. FFmpeg failure or empty output → `media_decode_failed`. |
| `effective_fps(source_fps, requested) -> f32` | `min(requested, source fps)` for video; `min(requested, 30)` for stills. |

`VideoInfo` (`serde` camelCase): `path`, `width`, `height`, `fps` (f32), `duration` (seconds, f64), `frames` (u32), `video_codec`, `pixel_format`, `audio: Option<AudioInfo>`, `size_bytes` (u64), `rotation` (degrees, i32). Helpers: `frame_count()`, `time_of_frame(idx)`, `frame_at(t)`, `to_json()`. Video files are never modified; GLYPH reads them with FFmpeg and writes exports elsewhere.

## Playback (`player.rs`)

- `VideoSource::open(path)` validates and probes a file; `frame(idx)` / `current_frame()` decode the requested frame (through `FrameCache`); `tick(dt)` advances the clock and returns a new frame only when the frame index changed; `thumbnails(n)` returns evenly spaced `(frame_index, bitmap)` pairs for the timeline strip.
- `Playback { info, playing, speed, time, … }` is the clock: `play`, `pause`, `toggle`, `stop`, `seek(t)`, `seek_frame`, `step(delta)`, `set_speed(f32)` (allowed range 0.25×–4×; out of range → `invalid_parameter`), `advance(dt) -> bool` (true when the frame index changed; loops when `loop_on`), `current_frame()`, `duration()`.
- `FrameCache::new(budget)`: LRU cache of decoded frames keyed by frame index with a byte budget (`DEFAULT_CACHE_BYTES = 256 MiB`); `get`, `insert` (evicts oldest until within budget; a single frame larger than the budget returns `invalid_parameter`), `clear`, `len`, `bytes`.

The bridge `App` keeps the video session (`open_video_session`, `video_toggle_play`, `video_pause`, `video_set_speed`, `video_seek`, `video_step`, `video_tick`) and exposes the current time and playing flag to the Media workspace.

## Limits (`limits.rs`)

| Constant | Value | Applies to |
|---|---|---|
| `HARD_CEILING` | 200 MiB | Any imported file, refused before decoding (`media_hard_ceiling`) |
| `MAX_IMAGE_BYTES` | 40 MiB | Decoded still files |
| `MAX_IMAGE_PIXELS` | 25,000,000 | Still width × height |
| `MAX_VIDEO_BYTES` | 150 MiB | Video files on disk |
| `MAX_STILL_DIM` | 16,384 px | Larger side of a still render/export |
| `MAX_GIF_DIM` | 2,048 px | GIF width/height |
| `MAX_GIF_PIXELS` | 4,000,000 | GIF width × height |
| `MAX_VIDEO_EXPORT_FRAMES` | 9,000 | MP4/WebM/GIF frame count |

Extension lists: `IMAGE_EXTENSIONS = png jpg jpeg webp gif bmp tif tiff`; `VIDEO_EXTENSIONS = mp4 mov webm mkv avi m4v mpg mpeg ogv`. `is_image_path` and `is_video_path` test a path's extension case-insensitively.

## FFmpeg in this workspace

`.tools/ffmpeg/bin/ffmpeg` here is a Linux x86-64 build, enough for `cargo test` and local smoke runs. Windows builds need a Windows `ffmpeg.exe` (and `ffprobe.exe` for packaging); place it at `.tools/ffmpeg/bin/ffmpeg.exe` before `scripts/package-windows.ps1` or set `GLYPH_FFMPEG`. FFmpeg is never downloaded at build time.

## Tests

`tests/suite/tests/media.rs` (8 tests): `png_roundtrip_and_recipe_chunk`, `still_encoders`, `rejects_unsupported_and_oversized_images`, `still_dimension_ceiling`, `ffmpeg_is_bundled`, `parse_ffmpeg_output`, `video_probe_frame_decode_and_playback` (FFmpeg `lavfi` clip), `frame_cache_evicts_least_recently_used`.
