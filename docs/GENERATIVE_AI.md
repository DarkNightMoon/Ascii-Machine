# Generative presets and AI providers

GLYPH ships 171 generative presets and can drive three provider kinds. The feature is optional: rendering, effects, Flow, export and project files work without any provider. Preset data lives in `crates/glyph-presets/src/generative.rs`; provider calls, credits and history live in `crates/glyph-ai`.

## Presets (`crates/glyph-presets`)

`GEN_PRESETS` has 171 entries in 10 groups (`GenGroup::ALL`). Each `GenPreset` carries:

| Field | Meaning |
|---|---|
| `id`, `name`, `group` | Stable identifiers (`group.id()` in camelCase) |
| `description` | Original description text |
| `prompt`, `negative` | Prompt template and negative prompt authored for GLYPH |
| `default_strength`, `default_aspect` | Suggested starting values |
| `aspects` | Supported subset of `ASPECT_RATIOS` (`1:1`, `4:5`, `3:4`, `2:3`, `3:2`, `16:9`, `9:16`) |
| `resolutions` | Supported subset of `RESOLUTIONS` (`1K` = 1024, `2K` = 2048, `4K` = 4096) |
| `providers` | Supported subset of `PROVIDERS` (`comfyui`, `openai-images`, `generic-http`) |
| `suggested_mode` | Render mode id to apply after generation |

- **Strength** is 0–100 split into four bands: `Subtle` 10–30, `Balanced` 31–60, `Strong` 61–85, `Full` 86–100 (`StrengthBand::from_strength`); values outside 0–100 or below 10 are rejected. `render_prompt(strength, direction)` appends the band phrase and an optional "Extra direction" sentence; `validate_strength`, `validate_aspect`, `validate_resolution`, `credits(res)` (1/2/3 credits for 1K/2K/4K), `supports_provider`, `to_json` complete the API.
- `preset_by_id(id)`, `presets_in_group(group)`, `search(query)`, `validate_catalogue()` (unique ids/names, non-empty prompts, valid providers/aspects/resolutions) and `ALL_GROUPS`.
- Resolution dimensions: `glyph_ai::provider::dimensions_for(aspect, resolution)` picks width/height from the aspect and the resolution's long edge, then rounds each side to the nearest multiple of 64 (minimum 64, capped at 4096).

The Generate tab in Studio lists presets by group with search, aspect/resolution/strength controls, a direction field, provider status and a Run button.

## Providers (`crates/glyph-ai/src/provider.rs`, `http.rs`, `comfyui.rs`)

`ProviderStatus` is `Ready`, `NotConfigured`, `ServerUnreachable` or `Disabled`. The trait `ImageProvider` has `id()`, `name()`, `is_local()`, `status()`, `generate(req, progress, cancelled) -> GlyphResult<GeneratedImage>`.

| Provider id | Kind | Endpoint and configuration | Sends data off the machine |
|---|---|---|---|
| `comfyui` | Local | `GLYPH_COMFYUI_URL` (default `http://127.0.0.1:8188`), `GLYPH_COMFYUI_CHECKPOINT` (default `v1-5-pruned-emaonly.safetensors`). Builds a minimal img2img/txt2img API workflow (`ComfyUi::build_workflow`): EmptyLatentImage (64-aligned dimensions) → CheckpointLoaderSimple → CLIPTextEncode (positive/negative) → KSampler (24 steps, cfg 6.5, euler/normal, denoise = strength/100) → VAEDecode → SaveImage. Submits `/prompt`, polls `/history/<id>` every 400 ms up to 600 s (then `gen_timeout` "ComfyUI did not finish within 10 minutes"), downloads the image from `/view`. `is_local()` is true; no sign-in required. | No |
| `openai-images` | Hosted (OpenAI-compatible) | Registered when `GLYPH_AI_BASE_URL` is set. The key comes from the env var named by `GLYPH_AI_KEY_ENV` (default `GLYPH_AI_API_KEY`), read at request time only and never written to settings or project files; `GLYPH_AI_MODEL` (default `gpt-image-1`). Requires `signed_in`. | Yes: prompt and optional source JPEG |
| `generic-http` | Reserved tag | `PROVIDERS` lists `generic-http` as a preset provider tag, but the current build only registers `comfyui` and `openai-images` (the latter is itself a generic OpenAI-compatible HTTP client pointed at `GLYPH_AI_BASE_URL`). Presets tagged only `generic-http` report `gen_provider_unavailable`. | — |

HTTP layer (`http.rs`): 180 s global timeout per request, JSON `HttpResponse { status, body }`, error text truncated; non-2xx responses become `gen_failed` with the status and a short body excerpt. `Generator::with_defaults(now_ms, plan)` registers `comfyui` always and, when `GLYPH_AI_BASE_URL` is set, the HTTP provider with `signed_in: false`. `signed_in` is a field on `Generator`; non-local providers refuse with `gen_sign_in_required` until it is true. The desktop app does not ship a sign-in flow: leaving `signed_in` false means only local ComfyUI works out of the box, and with no `GLYPH_AI_*` variables only `comfyui` is registered.

`GeneratedImage { bitmap, provider, model, seed, revised_prompt }`. `Generator::source_jpeg(bitmap)` downsizes the source to a long edge of at most 1024 px and encodes JPEG; the request is only sent when `consent_to_send_source` is true (the bridge sets it when a source exists and the user starts a generation from the Generate tab).

## Credits, rate limit and history (`ledger.rs`)

| Constant | Value |
|---|---|
| `FREE_START_CREDITS` | 3 |
| `PRO_MONTHLY_CREDITS` | 10 per 30-day period |
| `PRO_QUARTERLY_CREDITS` | 30 per 90-day period |
| `PRO_YEARLY_CREDITS` | 120 per 365-day period |
| `RATE_LIMIT_COUNT` / `RATE_LIMIT_WINDOW_MS` | 10 attempts per 60 s |
| `MAX_SOURCE_BYTES` | 12 MiB for the source JPEG |

`Plan` is stored with the ledger; `Ledger::new(plan, now_ms)`, `refresh(now_ms)` (rolls the 30/90/365-day period for Pro plans; Free credits never reset because `period_ms()` is `u64::MAX`), `available()` (period credits minus used, plus `bought`), `rate_limited_for_ms(now_ms)`, `record_attempt`, `debit`, `refund`, `add_bought`. The ledger is in memory per session; there is no account server in this build.

`Generator::preflight(req, provider_id, now_ms)` checks, in order: preset exists (`unknown_parameter`), strength, aspect and resolution (`invalid_parameter`), provider in the preset's list and registered (`gen_provider_unavailable`), sign-in for hosted providers (`gen_sign_in_required`), consent for source media (`invalid_parameter`), source size (`gen_source_too_large`), rate limit (`gen_rate_limited`, message includes wait seconds), credits (`gen_out_of_credits`), and resolution dimensions. It returns the credit cost.

`Generator::generate` then records the attempt, debits credits, calls the provider and streams progress (`GenProgress` percent/step) / polls the cancel callback. On provider failure it refunds the credits, appends a `failed: true, refunded: true` history entry and returns the provider error. On success it appends a history entry with credits and provider details.

## In the app

`App::generate(preset_id, strength, aspect, resolution, direction, provider_id)` in `crates/glyph-gpui-bridge/src/app.rs` builds the request with `Generator::request_for`, attaches `source_jpeg` when a source exists, picks the provider (explicit or `choose_provider`), runs generation synchronously, encodes the result to PNG, stores it as an embedded asset `gen-N`, sets it as the source, records an entry in `doc.generation_history` (`preset`, `prompt`, `strength`, `aspect`, `resolution`, `provider`, `model`, `seed`, `revisedPrompt`, `at`), imports it into the asset library as `AssetKind::Generated`, and pushes an undo checkpoint "Generate image". Results appear in the Studio preview and are saved with the project.

## Error codes

`gen_sign_in_required`, `gen_out_of_credits`, `gen_rate_limited`, `gen_source_too_large`, `gen_timeout`, `gen_refund_failed`, `gen_failed`, `gen_provider_unavailable`. `GlyphError::gen_sign_in_required()`, `gen_out_of_credits(need, have)` and `gen_rate_limited(retry_ms)` build the user-facing messages.

## Tests

- `tests/suite/tests/presets.rs` (9 tests): catalogue has 171 presets in 10 groups; published names present with fields; per-preset validation and prompt rendering; strength bands; search and groups; recipes match mode ids; recipe reset/layer and encode/decode round trip; recipe file and library.
- `tests/suite/tests/ai_assets_bridge.rs` (6 tests): ledger debit/refund/rollover/rate limit; preflight checks; failure refunds and records history; success debits and returns dimensions; ComfyUI workflow shape; source JPEG is bounded.
