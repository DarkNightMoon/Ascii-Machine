# GPU interop

GLYPH keeps the CPU renderer as the reference and can run the final grade pass on the GPU through wgpu 27.

## Feature flags and backends

`Cargo.toml` declares:

```toml
wgpu = { version = "27", default-features = false, features = ["wgsl", "vulkan", "dx12", "noop"] }
```

| Backend | Purpose |
|---|---|
| `dx12` | Direct3D 12 on Windows (preferred on Windows 10/11). |
| `vulkan` | Vulkan on Windows/Linux. |
| `noop` | wgpu validation-only device used when no real adapter exists; compiles and validates every shader and pipeline but produces no pixels. |

`GpuPostProcessor::new()` tries adapters in this order and keeps the first that succeeds:

1. `Backends::PRIMARY` (Vulkan, Metal, Direct3D 12, WebGPU — the real hardware path; wgpu picks the adapter it ranks best).
2. `Backends::NOOP` with `backend_options.noop.enable = true` (validation only).

```mermaid
sequenceDiagram
    participant App as App::enable_gpu_post
    participant Gpu as GpuPostProcessor::new
    participant W as wgpu Instance
    App->>Gpu: try PRIMARY (HighPerformance)
    Gpu->>W: request_adapter + request_device
    alt hardware adapter
        W-->>Gpu: Device + Queue
    else no hardware adapter
        Gpu->>W: try NOOP (validation)
        W-->>Gpu: noop Device
    end
    Gpu-->>App: pipelines or error
```

`GpuPostProcessor::is_validation_only()` is true for the noop backend. `App::enable_gpu_post()` only attaches the processor for real adapters; on a noop-only machine the app prints `CPU (no GPU adapter)` and stays on the CPU grade. On a real adapter it records `GPU post: Direct3D 12` / `Vulkan` / `OpenGL`.

## Shaders

Eight standalone post shader programs plus a shared helper reference file live in `shaders/post/` and are embedded with `include_str!`. Each pipeline shader declares its own helpers and entry points (`vs_main`/`fs_main`) plus the shared `Params` layout; `common.wgsl` is validated on its own by `validate_all_shaders()`:

| Shader | Uniform use |
|---|---|
| `common.wgsl` | Shared helpers (hash, FBM, luma), not a pipeline on its own. |
| `grade.wgsl` | Levels (`in_black`, `in_white`, `gamma`, `out_black`, `out_white` normalised 0..1), then HSL saturation multiplier and hue shift (degrees). Mirrors `glyph_effects::grade::apply_grade`. Tone curves are not implemented on the GPU. |
| `blur.wgsl` | Separable Gaussian; `p0 = (radius_px, dir_x, dir_y, 0)`. |
| `chromatic.wgsl` | Chromatic aberration / channel split. |
| `glitch.wgsl` | Row displacement, block jitter and RGB split. |
| `halftone.wgsl` | Halftone dot / line screen. |
| `pixelate.wgsl` | Block pixelation. |
| `threshold.wgsl` | Luma threshold with softness. |
| `vignette_scanlines.wgsl` | Vignette and scanline darkening. |

### Uniform block

All shaders bind the same layout:

| Binding | Resource |
|---|---|
| `@group(0) @binding(0)` | source `texture_2d<f32>` (RGBA8Unorm, uploaded from `Bitmap`) |
| `@group(0) @binding(1)` | linear clamp-to-edge sampler |
| `@group(0) @binding(2)` | `PostUniforms` uniform buffer |

`PostUniforms` is 80 bytes of `f32`: `res = (width, height, frame, time)` followed by four `vec4` parameter blocks `p0..p3` — the same shape the shaders declare as `Params`.

### Rendering a pass

`GpuPostProcessor::render_pass(name, &src, uniforms)`:

1. Uploads `src` RGBA bytes to an input texture (`write_texture`).
2. Creates an `RGBA8Unorm` output texture (`RENDER_ATTACHMENT | COPY_SRC`).
3. Binds the pipeline, sampler, texture and uniform buffer; draws a fullscreen triangle (`draw(0..3, 0..1)`).
4. Copies the output texture into a padded readback buffer (`bytes_per_row` aligned to 256 bytes).
5. Maps asynchronously, calls `device.poll(PollType::wait_indefinitely())`, unpads rows and returns a `Bitmap`.

`apply_passes` chains passes (each output feeds the next), and `apply_grade(src, &grade, frame, time)` builds the uniform block for `grade.wgsl`. `apply_grade` returns `Err` when `grade.curve` is set so the pipeline falls back to the CPU grade.

## Where the GPU runs

- Preview: `App::enable_gpu_post()` (called from the desktop binary with `--gpu` or `GLYPH_GPU=1`) attaches a processor; `render_preview_inner` passes it into `PipelineInput::with_gpu`. The pipeline uses the GPU grade only when `apply_grade` succeeds, otherwise it uses the CPU grade.
- Export: always uses the CPU pipeline. GPU export is not wired yet (tracked in `FEATURE_MATRIX.md`).
- Tests: `tests/suite/tests/render.rs::gpu_post_shaders_validate_and_grade_pass_runs` creates `GpuPostProcessor::new()`, asserts all 8 pipelines are present, runs the grade pass and, when a real adapter exists, compares the GPU result with the CPU grade (max channel difference ≤ 3). On noop it verifies that the pass ran and pixels are not produced.

## Parity notes

- `grade.wgsl` is a port of the CPU levels/gamma/HSL path. `curve` is CPU-only; `apply_grade` refuses it rather than silently diverging.
- The other post shaders are standalone implementations of the same visual effect, not bit-exact ports of `glyph-effects`; they are not yet wired into the preview chain (only `grade` is called by the pipeline). The CPU effects remain the reference for golden images.

## Adding a shader

1. Put `<name>.wgsl` in `shaders/post/` using the common bind layout.
2. Add `<name>` to `PIPELINE_SHADERS` in `crates/glyph-render/src/gpu.rs`.
3. Run `cargo test -p glyph-tests --test render gpu_post`. On a machine without a GPU the noop device still compiles and validates the new pipeline; `validate_all_shaders()` in `gpu.rs` also runs naga parsing/validation on every shader file.
