# Limits and error codes

Every failure in GLYPH is a `GlyphError { code, message, details }` (`crates/glyph-core/src/error.rs`). `code` is a stable machine string (never renamed once published), `message` is written to be shown to the user as-is, and `details` is optional JSON. `GlyphError::envelope()` wraps it as `{ "error": { "code", "message", "details" } }`. `Display` prints `message`; `From<std::io::Error>` maps to `io_error` and `From<serde_json::Error>` to `invalid_parameter`.

## Limits

| Limit | Value | Constant | Where |
|---|---|---|---|
| Any imported file | 200 MiB | `glyph_media::limits::HARD_CEILING` | before decode/validation |
| Decoded image bytes | 40 MiB | `MAX_IMAGE_BYTES` | `decode_image` |
| Image pixels | 25,000,000 | `MAX_IMAGE_PIXELS` | header check before decode |
| Video file size | 150 MiB | `MAX_VIDEO_BYTES` | `validate_video_file` |
| Still export long edge | 16,384 px | `MAX_STILL_DIM` | `render_frame`, `encode_still` |
| Animated export dimension | 8,192 px | `render_frame` | GIF/MP4/WebM |
| GIF width/height | 2,048 px | `MAX_GIF_DIM` | `export_gif` |
| GIF pixels | 4,000,000 | `MAX_GIF_PIXELS` | `export_gif` |
| Video export frames | 9,000 | `MAX_VIDEO_EXPORT_FRAMES` | `validate_options`, `export_gif` |
| Export scale | 1.0–4.0 | — | `validate_options`, `Document::validate` |
| Export fps | (0, 120] | — | `validate_options`, `Document::validate` |
| Playback speed | 0.25×–4.0× | — | `Playback::set_speed` |
| Frame cache | 256 MiB default | `DEFAULT_CACHE_BYTES` | `FrameCache` |
| Project header | 16 MiB | `glyph_project::codec::MAX_HEADER` | `decode` |
| Project asset | 512 MiB | `MAX_ASSET` | `decode`/`encode` |
| Project assets | 256 | `MAX_ASSETS` | `decode` |
| Project asset key | 256 bytes | — | `decode`/`encode` |
| Generative source JPEG | 12 MiB | `glyph_ai::ledger::MAX_SOURCE_BYTES` | `preflight` |
| Generative attempts | 10 per 60 s | `RATE_LIMIT_COUNT` / `RATE_LIMIT_WINDOW_MS` | `Ledger` |
| Recent projects | 20 | `ProjectStore::MAX_RECENT` | `recent.json` |
| Autosave interval | 1,000–3,600,000 ms (default 30,000) | `MIN_AUTOSAVE_MS` / `MAX_AUTOSAVE_MS` | settings clamp |
| Zoom | 0.1×–8.0× | `MIN_ZOOM` / `MAX_ZOOM` | settings clamp |
| Undo history | 100 steps | `glyph_gpui_bridge::history::MAX_HISTORY` | bridge undo stack |

## Error codes

| Code | Meaning | Typical source |
|---|---|---|
| `media_hard_ceiling` | File exceeds 200 MiB | `glyph_media` import |
| `media_image_too_large` | Image exceeds 40 MiB or 25 MP | `decode_image` |
| `media_video_too_large` | Video exceeds 150 MiB | `validate_video_file` |
| `media_unsupported_format` | Extension or signature not supported; video with no video stream | image decode, video probe |
| `media_decode_failed` | Codec failed or frame decode returned nothing | image decode, `decode_frame` |
| `media_codec_unsupported` | Video codec not recognised | video probe |
| `media_ffmpeg_missing` | FFmpeg not found (see `GLYPH_FFMPEG`) | `require_ffmpeg` |
| `media_ffmpeg_failed` | FFmpeg ran and failed (non-zero exit, no output) | probe, decode, export |
| `style_needs_pro` | Pro style applied while `allow_pro` is off | render/apply style |
| `effect_needs_pro` | Pro effect enabled while `allow_pro` is off | post chain validation |
| `unknown_parameter` | Parameter or preset id does not exist | mode params, Flow, generative |
| `invalid_parameter` | Value out of range, wrong type, bad choice, bad crop, lock held, duplicate id | everywhere |
| `recipe_malformed` | Damaged/truncated/newer project or recipe file; also wraps all `decode` failures | project decode, recipe decode |
| `recipe_needs_newer_version` | File written by a newer format version | `parse_header`, `migrate` |
| `recipe_not_found` | Recipe id not in the library | recipe lookup |
| `export_source_too_large` | Still larger side > 16,384 px, or export with no source | export |
| `export_frame_limit` | Frame count > 9,000 | export |
| `export_gif_limit` | GIF > 2,048 px or > 4 MP | `export_gif` |
| `export_animation_floor` | Defined in `codes` and `error::animation_floor()`; no current call site (animated exports with tiny durations are caught by `export_frame_limit` only on the high end) | reserved |
| `export_encode_failed` | Encoder error, including "export cancelled" | still/GIF/video encoders |
| `export_format_unavailable` | Requested format not supported | `encode_still`, format parsing |
| `flow_invalid_graph` | Missing node, dangling edge, no output image | Flow engine |
| `flow_cycle` | Graph contains a cycle | Flow validate/connect/toposort |
| `flow_port_type_mismatch` | Edge connects incompatible socket types | Flow connect |
| `flow_unknown_node` | Node kind not in catalogue | Flow |
| `gen_sign_in_required` | Hosted provider used without sign-in | generative preflight |
| `gen_out_of_credits` | Not enough credits (message names need and have) | generative preflight |
| `gen_rate_limited` | More than 10 attempts in 60 s (message names wait) | generative preflight |
| `gen_source_too_large` | Source JPEG > 12 MiB | generative preflight |
| `gen_timeout` | ComfyUI did not finish in 600 s | ComfyUI provider |
| `gen_refund_failed` | Reserved for ledger refund failures | ledger |
| `gen_failed` | Provider error or cancellation | providers |
| `gen_provider_unavailable` | Unknown provider, preset/provider mismatch, or none configured | preflight, bridge |
| `storage_error` | Asset library (SQLite) failure | `glyph_assets` |
| `io_error` | Filesystem read/write failure (message includes the path) | project store, settings, export |
| `unsupported` | Feature not available on this platform/build | misc |

## Where errors surface in the UI

- Bridge calls return `GlyphResult`; the desktop app forwards `Err` to `App::error`, which sets a toast and `last_error` in the status bar. Dialogs show inline errors under their action button.
- Export failures keep the `ExportState::Failed { code, message }` on the Export sheet.
- Flow errors are prefixed with the node, e.g. `node 'render.style-2' (Style): unknown parameter 'foo'`.
- Headless smoke prints `GLYPH_SMOKE_FAIL <message>` and exits non-zero.
