//! GPU post-processing: WGSL shaders, validation and pipeline creation.
//!
//! The shaders in `shaders/post/` are the real post-processing programs used
//! by the interactive GPU path. They are compiled and validated with wgpu's
//! WGSL front-end (`wgpu::naga`) so that shader errors are caught without a
//! GPU, and full render pipelines are created on a wgpu device when one is
//! available (using the `noop` backend for validation-only runs on machines
//! without a graphics adapter).
//!
//! The pixel-exact renderer used for export and tests is the CPU reference
//! implementation in `crate::render_style`; the GPU path mirrors the same
//! effects (`grade`, `blur`, `vignette_scanlines`, `chromatic`, `halftone`,
//! `pixelate`, `glitch`, `threshold`).

/// Bundled post-processing shaders: (name, WGSL source).
pub const POST_SHADERS: &[(&str, &str)] = &[
    ("common", include_str!("../../../shaders/post/common.wgsl")),
    ("grade", include_str!("../../../shaders/post/grade.wgsl")),
    ("blur", include_str!("../../../shaders/post/blur.wgsl")),
    (
        "vignette_scanlines",
        include_str!("../../../shaders/post/vignette_scanlines.wgsl"),
    ),
    (
        "chromatic",
        include_str!("../../../shaders/post/chromatic.wgsl"),
    ),
    (
        "halftone",
        include_str!("../../../shaders/post/halftone.wgsl"),
    ),
    (
        "pixelate",
        include_str!("../../../shaders/post/pixelate.wgsl"),
    ),
    ("glitch", include_str!("../../../shaders/post/glitch.wgsl")),
    (
        "threshold",
        include_str!("../../../shaders/post/threshold.wgsl"),
    ),
];

/// Shaders that are compiled as standalone pipelines (each declares vs_main /
/// fs_main and its own Params struct matching the shared layout).
pub const PIPELINE_SHADERS: &[&str] = &[
    "grade",
    "blur",
    "vignette_scanlines",
    "chromatic",
    "halftone",
    "pixelate",
    "glitch",
    "threshold",
];

/// Validate a WGSL module with naga's parser and validator. Returns the entry
/// point names on success.
pub fn validate_wgsl(source: &str) -> Result<Vec<String>, String> {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .map_err(|e| format!("wgsl parse error: {}", e.emit_to_string(source)))?;
    let mut validator = wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .map_err(|e| format!("wgsl validation error: {:?}", e))?;
    Ok(module.entry_points.iter().map(|e| e.name.clone()).collect())
}

/// Validate every bundled pipeline shader. Returns `(name, result)` pairs.
pub fn validate_all_shaders() -> Vec<(&'static str, Result<Vec<String>, String>)> {
    let mut out = Vec::new();
    // common.wgsl is a shared snippet library; check it parses on its own too.
    for &(name, source) in POST_SHADERS {
        let res = validate_wgsl(source);
        if name == "common" {
            // common.wgsl has no entry points; parsing alone is the check.
            out.push((name, res.map(|_| Vec::new())));
        } else {
            out.push((name, res));
        }
    }
    out
}

/// The uniform block layout shared by every post shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PostUniforms {
    pub res: [f32; 4],
    pub p0: [f32; 4],
    pub p1: [f32; 4],
    pub p2: [f32; 4],
    pub p3: [f32; 4],
}

impl PostUniforms {
    pub fn new(width: u32, height: u32, frame: u64, time: f64) -> Self {
        Self {
            res: [width as f32, height as f32, frame as f32, time as f32],
            p0: [0.0; 4],
            p1: [0.0; 4],
            p2: [0.0; 4],
            p3: [0.0; 4],
        }
    }
}

/// A wgpu device used to compile post shaders into render pipelines.
pub struct GpuPostProcessor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Vec<(String, wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    backend: wgpu::Backend,
}

impl GpuPostProcessor {
    /// Create the processor. Requests a real GPU adapter first and falls back
    /// to wgpu's `noop` backend (shader/pipeline validation without pixel
    /// output) when no adapter is available.
    pub fn new() -> Result<Self, String> {
        let real = Self::try_backends(wgpu::Backends::PRIMARY, "glyph-post-gpu");
        match real {
            Ok(p) => Ok(p),
            Err(_) => Self::try_backends(wgpu::Backends::NOOP, "glyph-post-noop"),
        }
    }

    fn try_backends(backends: wgpu::Backends, label: &'static str) -> Result<Self, String> {
        let mut desc = wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        };
        if backends == wgpu::Backends::NOOP {
            desc.backend_options.noop.enable = true;
        }
        let instance = wgpu::Instance::new(&desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .map_err(|e| format!("no adapter: {e}"))?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some(label),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            ..Default::default()
        }))
        .map_err(|e| format!("no device: {e}"))?;
        let mut pipelines: Vec<(String, wgpu::RenderPipeline, wgpu::BindGroupLayout)> = Vec::new();
        for &name in PIPELINE_SHADERS {
            let src = POST_SHADERS
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, s)| *s)
                .unwrap_or("");
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("glyph-post-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[&layout],
                push_constant_ranges: &[],
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
            pipelines.push((name.to_string(), pipeline, layout));
        }
        Ok(Self {
            device,
            queue,
            pipelines,
            backend: info.backend,
        })
    }

    pub fn backend(&self) -> wgpu::Backend {
        self.backend
    }

    /// True when running on the software `noop` backend (pipeline validation
    /// only, no pixel output).
    pub fn is_validation_only(&self) -> bool {
        self.backend == wgpu::Backend::Noop
    }

    pub fn backend_name(&self) -> &'static str {
        match self.backend {
            wgpu::Backend::Vulkan => "Vulkan",
            wgpu::Backend::Dx12 => "Direct3D 12",
            wgpu::Backend::Metal => "Metal",
            wgpu::Backend::Gl => "OpenGL",
            wgpu::Backend::BrowserWebGpu => "WebGPU",
            wgpu::Backend::Noop => "noop",
        }
    }

    pub fn pipeline_names(&self) -> Vec<&str> {
        self.pipelines.iter().map(|(n, _, _)| n.as_str()).collect()
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Run one named post shader over `src` and read the result back.
    ///
    /// On the validation-only `noop` backend the pass is submitted and the
    /// readback buffer is returned, which is zero-filled because noop produces
    /// no pixels; callers that need pixels on such a machine should use the
    /// CPU reference path in `glyph-effects`.
    pub fn render_pass(
        &self,
        name: &str,
        src: &glyph_core::Bitmap,
        uniforms: PostUniforms,
    ) -> Result<glyph_core::Bitmap, String> {
        if src.width == 0 || src.height == 0 {
            return Err("gpu post: empty image".into());
        }
        let (_, pipeline, layout) = self
            .pipelines
            .iter()
            .find(|(n, _, _)| n == name)
            .ok_or_else(|| format!("gpu post: unknown pass '{name}'"))?;
        let max_dim = self.device.limits().max_texture_dimension_2d;
        if src.width > max_dim || src.height > max_dim {
            return Err(format!(
                "gpu post: {}x{} exceeds the device texture limit {max_dim}",
                src.width, src.height
            ));
        }
        let (w, h) = (src.width, src.height);
        let extent = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let tex_desc = |label: &'static str, usage: wgpu::TextureUsages| wgpu::TextureDescriptor {
            label: Some(label),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage,
            view_formats: &[],
        };
        let in_tex = self.device.create_texture(&tex_desc(
            "glyph-post-in",
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
        ));
        let pixels = if src.data.len() == (w * h * 4) as usize {
            src.data.clone()
        } else {
            let mut v = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let px = src.get(x as i32, y as i32);
                    let i = ((y * w + x) * 4) as usize;
                    v[i..i + 4].copy_from_slice(&px);
                }
            }
            v
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &in_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            extent,
        );
        let out_tex = self.device.create_texture(&tex_desc(
            "glyph-post-out",
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        ));
        let in_view = in_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let out_view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glyph-post-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ubuf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glyph-post-uniforms"),
            size: std::mem::size_of::<PostUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue
            .write_buffer(&ubuf, 0, bytemuck::bytes_of(&uniforms));
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glyph-post-bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&in_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: ubuf.as_entire_binding(),
                },
            ],
        });

        let padded = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glyph-post-readback"),
            size: (padded as u64) * (h as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("glyph-post-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glyph-post-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &out_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            extent,
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("gpu post: poll failed: {e:?}"))?;
        rx.recv()
            .map_err(|e| format!("gpu post: map callback dropped: {e}"))?
            .map_err(|e| format!("gpu post: buffer map failed: {e}"))?;
        let mapped = slice.get_mapped_range();
        let mut out = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            let src_row = &mapped[y * padded as usize..y * padded as usize + (w * 4) as usize];
            out[y * (w * 4) as usize..(y + 1) * (w * 4) as usize].copy_from_slice(src_row);
        }
        drop(mapped);
        readback.unmap();
        Ok(glyph_core::Bitmap::from_rgba(w, h, out))
    }

    /// Run a chain of `(pass_name, uniforms)` passes in order.
    pub fn apply_passes(
        &self,
        src: &glyph_core::Bitmap,
        passes: &[(&str, PostUniforms)],
    ) -> Result<glyph_core::Bitmap, String> {
        let mut cur = src.clone();
        for (name, uniforms) in passes {
            cur = self.render_pass(name, &cur, *uniforms)?;
        }
        Ok(cur)
    }

    /// GPU equivalent of the CPU grade pass: levels, gamma, HSL saturation and
    /// hue shift. Curves are not in the shader; `Err` is returned when the
    /// grade contains one so callers fall back to the CPU pass.
    pub fn apply_grade(
        &self,
        src: &glyph_core::Bitmap,
        grade: &glyph_effects::grade::Grade,
        frame: u64,
        time: f64,
    ) -> Result<glyph_core::Bitmap, String> {
        if grade.curve.is_some() {
            return Err("gpu grade: tone curves are CPU-only".into());
        }
        let mut u = PostUniforms::new(src.width, src.height, frame, time);
        let (mut in_black, mut in_white, mut gamma) = (0.0f32, 1.0f32, 1.0f32);
        let (mut out_black, mut out_white) = (0.0f32, 1.0f32);
        if let Some(levels) = &grade.levels {
            in_black = (levels.in_black / 255.0).clamp(0.0, 1.0);
            in_white = (levels.in_white / 255.0)
                .clamp(0.0, 1.0)
                .max(in_black + 1e-4);
            gamma = levels.gamma.max(0.05);
            out_black = (levels.out_black / 255.0).clamp(0.0, 1.0);
            out_white = (levels.out_white / 255.0).clamp(0.0, 1.0);
        }
        let saturation = (grade.saturation / 100.0).clamp(0.0, 2.0);
        u.p0 = [in_black, in_white, gamma, saturation];
        u.p1 = [grade.hue, out_black, out_white, 0.0];
        self.render_pass("grade", src, u)
    }
}
