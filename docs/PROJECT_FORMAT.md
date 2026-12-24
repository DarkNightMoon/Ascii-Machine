# Project format (`.glyphproj`)

`crates/glyph-project` defines the versioned document and its container. Extension: `.glyphproj` (`glyph_project::EXT` in `store.rs`, re-exported as `PROJECT_EXT`). Format tag: `glyph-project`, current format version `1` (`FORMAT`, `VERSION` in `model.rs`).

## Container layout (`codec.rs`)

All integers are little-endian.

| Offset | Size | Field |
|---|---|---|
| 0 | 9 | Magic bytes `GLYPHPROJ` |
| 9 | 1 | File format version (`VERSION`, currently `1`) |
| 10 | 4 | Header JSON length (`u32`) |
| 14 | N | Header JSON: `{ "format": "glyph-project", "version": 1, "document": { ... } }` |
| — | 4 | Embedded asset count (`u32`) |
| — | 4 + K + 8 + D | Per asset: key length (`u32`), UTF-8 key, data length (`u64`), PNG bytes |
| end-4 | 4 | CRC32 of every preceding byte |

`encode(doc)` validates the document, serialises the header, writes assets in sorted key order (the asset table is a `BTreeMap`) and appends the checksum. `decode(bytes)` returns `Document` with `doc.assets` re-populated from the asset table.

### Safety limits

| Constant | Value | Meaning |
|---|---|---|
| `MAX_HEADER` | 16 MiB | Upper bound on header JSON |
| `MAX_ASSET` | 512 MiB | Upper bound on one embedded asset |
| `MAX_ASSETS` | 256 | Upper bound on embedded assets |
| asset key | 256 bytes | Keys are UTF-8, generated as `src-N` by `Document::embed_png` |

`decode` never panics on malformed input. Checks in order: minimum size, magic, file version, CRC32, header length, header JSON and `format` tag, asset count/key/data length, exact end-of-body position (rejects trailing bytes), then `Document::validate()`.

Error behaviour as implemented today: every failure from `decode` surfaces as code `recipe_malformed`, with a message naming the cause:

- missing signature → "missing GLYPH project signature"
- damaged file → "project checksum mismatch (file is damaged)"
- newer format → "project was saved by a newer GLYPH version (format N)" (also produced for format 0)
- unknown render mode → from `validate()`: "unknown render mode '<id>'"
- missing embedded asset → "embedded asset '<key>' is missing"

`parse_header` raises `recipe_needs_newer_version` internally, but `decode` wraps the lenient decoder and maps its string message to `recipe_malformed`; callers should match on the message text for the newer-version case.

### Forward/backward compatibility

Documents are stored as flexible per-section JSON (`params`, `pfx`, `grade`, `text_layers`, `layers`, `flow`, `generation_history`, `view`) and every field has a serde default. On load of a v1 container, `decode_lenient` inserts defaults for sections that may be missing from older files (`flow`, `timeline`, `export`, `crop`, `textLayers`) before deserialising, so an older file gains the new fields with defaults. Saving always writes the current `VERSION`.

For bare JSON documents (not the binary container), `glyph_project::store::migrate(serde_json::Value) -> GlyphResult<Document>` handles the pre-release v0 schema: it unwraps a `doc` field if present, adds a `meta` block (version 1) and a `source: { "kind": "none" }` when missing, and rejects versions above `VERSION` with `recipe_needs_newer_version`. It is not called by the container decoder.

## Document model (`model.rs`)

`Document` fields:

| Field | Type | Notes |
|---|---|---|
| `meta` | `ProjectMeta` | `id`, `name`, `author`, `description`, `version`, `created`, `modified` (ISO strings), `app_version` |
| `source` | `SourceRef` | Where the pixels come from |
| `mode` | `String` | Render mode id; must resolve via `RenderMode::from_id` |
| `params` | `BTreeMap<String, Json>` | Mode parameters |
| `pfx` | `Option<Json>` | Post-effect chain |
| `grade` | `Option<Json>` | Colour grade |
| `text_layers` | `Vec<Json>` | Serialised as `textLayers` |
| `layers` | `Vec<Json>` | Overlay/blend layers |
| `crop` | `Crop` | Crop rectangle plus rotation/flip (`glyph_core::Crop`) |
| `timeline` | `TimelineState` | `fps`, `duration_s`, loop and playback fields; both must be positive |
| `export` | `ExportConfig` | `scale` in 1.0..=4.0, `fps` in (0, 120], format, quality, … |
| `flow` | `FlowState` | `{ nodes, edges, view }` |
| `generation_history` | `Vec<Json>` | Generative jobs (see `docs/GENERATIVE_AI.md`) |
| `recipe_id` | `Option<String>` | Style recipe that produced the document |
| `view` | `Json` | UI view state |
| `assets` | `BTreeMap<String, Vec<u8>>` | Not in the header JSON (`#[serde(skip)]`); written as the asset table |

`Document::validate()` checks: `mode` is known, `crop` validates, export scale is 1–4, export fps is in (0, 120], timeline fps and duration are positive, and an `Embedded` source points at an existing asset.

`SourceRef` is tagged with `"kind"` (`rename_all = "camelCase"`):

| Variant | Fields | Use |
|---|---|---|
| `embedded` | `asset`, `name`, `width`, `height` | PNG stored in the asset table |
| `external` | `path`, `width`, `height` | File on disk; re-linked on open, never modified by GLYPH |
| `video` | `path`, `poster`, `width`, `height`, `time`, `duration`, `fps` | External video with an embedded still poster |
| `none` | — | Blank canvas (default) |

`Document::embed_png(name, png, width, height)` stores the PNG under key `src-N` and sets `source` to the matching `Embedded` variant.

## Store, autosave and recovery (`store.rs`)

`ProjectStore::new(data_dir)` keeps everything under one data directory (`--data-dir`, default per the app):

| File | Purpose |
|---|---|
| `autosave/<id>.glyphproj` | Autosave container; `<id>` is a hash of the project path or `untitled` |
| `autosave/<id>.json` | Sidecar metadata: `project` (original path or null), `name`, `saved` (ISO time) |
| `recent.json` | Up to `MAX_RECENT = 20` entries (`path`, `name`, `opened`) |
| `<name>.glyphproj.bak` | Previous version kept next to the project by `write_atomic` |
| `session.lock` | Exists while a session runs; its presence on startup means the previous run crashed (`begin_session`, `mark_clean_exit`, `crashed_last_run`) |

- `save` / `save_as` write atomically (temp file, copy the old file to `.glyphproj.bak`, rename temp over the target), fill `meta.name` from the file stem when empty, update `meta.modified` and add the project to recents. `save_as` appends `.glyphproj` when the given path has no extension.
- `open(path)` returns `OpenOutcome { document, recovered, notice }`. If the main file fails to decode, it tries the autosave, then `<name>.glyphproj.bak`, and sets `recovered = true` with a notice: "main project file is damaged (<cause>); recovered from autosave|backup". If all fail it returns `recipe_malformed` listing every cause tried.
- `autosave(path, doc)` is called by the app every `AUTOSAVE_INTERVAL_S = 30` seconds. `recover(path)` loads the autosave for a project, `list_recovery()` lists all pending recoveries, `clear_recovery(path)` removes one.
- On startup, if `crashed_last_run()` or an autosave exists, the app raises `Dialog::Recover { name, path }`; accepting loads the recovered document (see `docs/UI_ARCHITECTURE.md`).
- `recents()`, `add_recent()`, `remove_recent()`, `existing_recents()` (filters entries whose file no longer exists) manage the recent list.

## Tests

`tests/suite/tests/project.rs` (7 tests): round-trip with embedded asset, damaged/truncated files rejected, save/open/recents/`.bak` recovery, autosave recovery and crash flag, `migrate` from v0 and rejection of future versions, crop validation, and crop region/rotation/flip maths.
