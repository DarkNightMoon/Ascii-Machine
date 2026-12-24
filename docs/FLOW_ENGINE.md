# Flow engine

`crates/glyph-flow` is the node-graph engine behind the Flow workspace. It evaluates the same rendering pipeline as Studio, with typed sockets, validation, caching and per-node previews. The graph is persisted inside the project document (`Document::flow`).

## Graph model (`graph.rs`)

```rust
pub struct Graph { pub version: u32, pub nodes: Vec<Node>, pub edges: Vec<Edge>, pub view: View }
pub struct Node  { pub id, kind, title: String, pub x: f32, pub y: f32,
                   pub params: BTreeMap<String, serde_json::Value>, pub bypass: bool, pub collapsed: bool }
pub struct Port  { pub node: String, pub socket: String }
pub struct Edge  { pub from: Port, pub to: Port }
pub struct View  { pub x: f32, pub y: f32, pub zoom: f32, pub selected: Vec<String> }
```

All structs are `serde` camelCase. `Graph::from_json` / `to_json` validate and normalise the shape (version accepted is 0 or 1).

`Graph` methods:

| Method | Behaviour |
|---|---|
| `add_node(kind, x, y)` | Fails with `flow_unknown_node` for an unknown kind; fills the catalogue's default parameters; id is `next_id(kind)` (e.g. `render.style-1`). |
| `remove_node(id)` | Drops the node, its incident edges and its selection entry. |
| `duplicate_node(id)` | Copy offset by 32 px, no edges copied. |
| `move_node(id, x, y)` | Fails with `flow_invalid_graph` if the node is missing. |
| `set_param(id, key, value)` | Checks the key exists (`unknown_parameter`), the JSON type matches the parameter kind (`invalid_parameter`), and choice values are one of the allowed options. |
| `validate_connection(from, to)` | Rejects self-connection and duplicates (`invalid_parameter`), missing node/kind/socket (`flow_invalid_graph`, `flow_unknown_node`, `invalid_parameter`), incompatible types (`flow_port_type_mismatch`), and cycles (`flow_cycle`). |
| `connect(from, to)` | `validate_connection`, then replaces any existing edge into the same input socket (inputs take one connection). |
| `disconnect`, `disconnect_input`, `reachable`, `has_cycle`, `descendants` | Edge edits and graph queries. `descendants` includes the node itself. |
| `topo_order()` | Kahn's algorithm; returns `flow_cycle` if the graph has a cycle. |
| `validate()` | Duplicate ids, unknown kinds, unknown parameter keys (`unknown_parameter`), dangling edges, incompatible edge types (`invalid_parameter`), a cycle (`flow_cycle`), and every required input of a non-bypassed node connected (`invalid_parameter`, message "node '<id>' (<title>) is missing a connection to '<socket>'"). |
| `auto_layout(col_w, row_h)` | Places nodes in topological columns. |
| `summary()` | `{ nodes, edges, categories }` for diagnostics. |

Socket types (`catalog.rs`): `Image`, `Video`, `Number`, `Text`, `Bool`, `Color`, `Mask`, `Style`, `Effect`, `Any`. `SocketType::accepts` allows `Any` on either side and lets a `Video` input accept an `Image` output (first frame); everything else requires an exact match. Parameters have a `ParamKind`: `Float`, `Int`, `Bool`, `Text`, `Mode`, `Effect`, `Color` (`#rrggbb` or `#rrggbbaa`), `Choice(&[&str])`, `EffectParam`.

## Node catalogue (`catalog.rs`)

27 kinds in 7 categories:

| Category | Kinds |
|---|---|
| Inputs | `input.image`, `input.video`, `input.number`, `input.text`, `input.color` |
| Image manipulation | `transform.move`, `transform.crop`, `transform.rotate`, `transform.resize` |
| Rendering | `style.renderer`, `style.generic`, `style.effect`, `render.style`, `render.character`, `render.pixel`, `render.dither`, `render.geometric`, `render.procedural` |
| Effects | `effect.apply` (exposes one parameter socket per parameter of the chosen post effect, from `effect_node_params(key)`) |
| Compositing | `grade.colour`, `composite.blend`, `composite.composite`, `composite.mask` |
| Generative | `generative.generate` |
| Output | `output.image`, `output.video`, `output.export` |

`catalog::spec(kind)`, `categories()`, `nodes_in_category(cat)` and `default_params(kind)` give the editor its palette and defaults.

## Execution (`exec.rs`)

```rust
pub struct RunContext<'a> {
    pub images: HashMap<String, Bitmap>,   // keyed inputs for input.image
    pub allow_pro: bool,                   // default true in RunContext::new(); App sets it from Settings
    pub generate: Option<Generator<'a>>,   // callback for generative.generate
}
pub struct RunResult {
    pub outputs: HashMap<String, BTreeMap<String, Value>>, // node id -> socket -> value
    pub order: Vec<String>,                // topological evaluation order
    pub evaluated: Vec<String>,            // nodes recomputed this run
    pub cached: Vec<String>,               // nodes served from cache
}
```

`Value` is `Image(Arc<Bitmap>)`, `Video(Arc<Bitmap>)`, `Number(f32)`, `Text(String)`, `Bool(bool)`, `Color([u8; 4])`, `Mask(Arc<Vec<u8>>)`, `Style(Arc<State>)`, `Effect(Arc<PostFx>)`, or `None`.

`Engine`:

- `run(&mut self, graph, ctx) -> GlyphResult<RunResult>` validates the graph, walks `topo_order`, and for each node builds a cache key (FNV-1a over kind, bypass flag, serialised params, and every upstream `(socket, key)`; input nodes also hash the image bitmaps and `allow_pro`). A matching cache entry is reused (`cached`); otherwise the node is evaluated (`evaluated`) and cached. Node failures are returned as `GlyphError` with the node's code and message prefixed `node '<id>' (<title>): `.
- `preview(&mut self, graph, ctx) -> GlyphResult<Arc<Bitmap>>` runs the graph and returns the first `output.*` node's `image` socket (`flow_invalid_graph` "graph has no output node with an image" if none).
- `invalidate(&mut self, graph, node_id)` removes cached results for the node and its descendants; `invalidate_all()`, `cache_len()`, `is_cached(id)`.
- `bypass` passes the first input value straight to the first output of the node (for nodes with required inputs); it is part of the cache key.

`effect_node_params(key)` returns the `EffectParam` sockets for `effect.apply`.

## Errors

| Code | Raised by |
|---|---|
| `flow_invalid_graph` | missing node, dangling edge, missing preview image |
| `flow_cycle` | `topo_order`, `validate`, `validate_connection` |
| `flow_port_type_mismatch` | `validate_connection` |
| `flow_unknown_node` | `add_node`, `set_param`, `socket_type` |
| `unknown_parameter` | `set_param`, `validate` |
| `invalid_parameter` | `set_param` type/choice, `validate` required input/duplicate id, `validate_connection` self/duplicate |

`tests/suite/tests/flow.rs` asserts the error cases: cycle, type mismatch, missing required input, unknown kind and unknown parameter.

## In the app

`App` in `crates/glyph-gpui-bridge/src/app.rs` owns the `Engine` and the current graph (inside `doc.flow`). Flow edit methods (`add_flow_node`, `connect_flow`, `disconnect_flow`, `remove_flow_node`, `duplicate_flow_node`, `move_flow_node_live`, `select_flow_node`, `set_flow_param_live`, `toggle_flow_bypass`, `set_flow_view`) edit the graph and record undo steps. Cache staleness is handled by the per-node key (a changed parameter, edge or bypass flag changes the key and forces a re-run); deleting nodes calls `engine.invalidate(&flow, id)` and loading a document calls `engine.invalidate_all()`. `run_flow` loads the current document, puts the source bitmap into `RunContext` under keys `source` and `video`, copies `allow_pro` from settings, and stores the first output image in `flow_preview` along with `flow_evaluated` / `flow_cached` counts (status "Flow: N evaluated, M cached") or the error message in `flow_error`. The Flow canvas in `apps/glyph-desktop/src/flow.rs` draws node cards from the catalogue, sockets from `NodeSpec`, and drag-to-connect through `validate_connection`. Headless smoke `glyph --flow` builds and runs a 4-node graph (`GLYPH_SMOKE_OK ... flow_nodes=4 flow_eval=...`).

## Tests

`tests/suite/tests/flow.rs` (9 tests): `catalogue_covers_all_categories`, `connect_type_check_cycle_and_single_input`, `cycle_detection`, `missing_required_input_fails_validation`, `pipeline_runs_caches_and_invalidates`, `transforms_and_composite`, `blend_and_mask_and_grade_and_bypass`, `generative_node_uses_callback`, `serialization_duplicate_remove_and_layout`.
