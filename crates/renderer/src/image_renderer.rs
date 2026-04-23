//! Image render pipeline.
//!
//! `ImageRenderer` owns:
//! * The WGSL render pipeline
//! * The vertex / index buffers for the fullscreen quad
//! * The uniform buffer (updated every frame)
//! * The image texture and sampler
//! * The bind groups that wire them into the pipeline
//!
//! Every frame `draw()` is called. It:
//! 1. Writes fresh uniforms to the GPU
//! 2. Begins a render pass on the surface texture
//! 3. Draws the fullscreen quad
//!
//! egui compositing happens *after* this pass in the `app` crate.

use anyhow::{Context as _, Result};
use bytemuck::cast_slice;
use harmony_core::AppState;
use wgpu::util::DeviceExt as _;

use crate::{
    context::GpuContext,
    texture,
    uniforms::GpuUniforms,
    vertex::{Vertex, QUAD_INDICES, QUAD_VERTICES},
};

/// Shader hot-reload: track the file's modification time.
#[cfg(debug_assertions)]
struct ShaderWatcher {
    path: std::path::PathBuf,
    last_modified: std::time::SystemTime,
}

pub struct ImageRenderer {
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    uniform_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    _texture: wgpu::Texture,
    _texture_view: wgpu::TextureView,
    sampler: wgpu::Sampler,

    /// Path to the WGSL shader file (used for hot-reload in debug builds).
    shader_path: std::path::PathBuf,

    #[cfg(debug_assertions)]
    shader_watcher: ShaderWatcher,
}

impl ImageRenderer {
    /// Build the render pipeline.
    ///
    /// `shader_path` should point to `crates/shaders/image.wgsl` relative to
    /// the repository root. In production this would be embedded with
    /// `include_str!` but we keep it on disk for hot-reload ergonomics.
    pub fn new(ctx: &GpuContext, shader_path: std::path::PathBuf) -> Result<Self> {
        let device = &ctx.device;
        let queue = &ctx.queue;

        // ── Vertex + Index buffers ────────────────────────────────────────
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("quad_vertices"),
            contents: cast_slice(QUAD_VERTICES),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("quad_indices"),
            contents: cast_slice(QUAD_INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });

        // ── Uniform buffer ────────────────────────────────────────────────
        // Initialised with identity / defaults; overwritten each frame.
        let default_uniforms = GpuUniforms::from_state(&AppState::default());
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("uniforms"),
            contents: cast_slice(&[default_uniforms]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // ── Test texture ──────────────────────────────────────────────────
        let (_texture, _texture_view) =
            texture::generate_test_texture(device, queue).context("generate test texture")?;

        // ── Sampler ───────────────────────────────────────────────────────
        // Linear filtering for smooth zoom; clamp to edge avoids border artefacts.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("image_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // ── Bind group layout ─────────────────────────────────────────────
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image_bgl"),
            entries: &[
                // binding 0 — uniform buffer
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // binding 1 — texture
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                // binding 2 — sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = Self::create_bind_group(
            device,
            &bind_group_layout,
            &uniform_buffer,
            &_texture_view,
            &sampler,
        );

        // ── Pipeline ──────────────────────────────────────────────────────
        let pipeline = Self::build_pipeline(ctx, &bind_group_layout, &shader_path)?;

        #[cfg(debug_assertions)]
        let shader_watcher = ShaderWatcher {
            last_modified: std::fs::metadata(&shader_path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH),
            path: shader_path.clone(),
        };

        Ok(Self {
            pipeline,
            vertex_buffer,
            index_buffer,
            uniform_buffer,
            bind_group_layout,
            bind_group,
            _texture,
            _texture_view,
            sampler,
            shader_path,
            #[cfg(debug_assertions)]
            shader_watcher,
        })
    }

    /// Replace the current image texture with a new one loaded from disk.
    pub fn replace_texture(&mut self, ctx: &GpuContext, path: &std::path::Path) -> Result<()> {
        let (new_tex, new_view) = texture::load_image_file(&ctx.device, &ctx.queue, path)?;
        self._texture = new_tex;
        self._texture_view = new_view;
        self.bind_group = Self::create_bind_group(
            &ctx.device,
            &self.bind_group_layout,
            &self.uniform_buffer,
            &self._texture_view,
            &self.sampler,
        );
        Ok(())
    }

    /// Replace the current image texture with raw RGBA8 data.
    pub fn replace_texture_from_rgba8(
        &mut self,
        ctx: &GpuContext,
        width: u32,
        height: u32,
        data: &[u8],
    ) -> Result<()> {
        let (new_tex, new_view) = texture::create_texture_from_rgba8(
            &ctx.device,
            &ctx.queue,
            width,
            height,
            data,
            "user_image",
        )?;
        self._texture = new_tex;
        self._texture_view = new_view;
        self.bind_group = Self::create_bind_group(
            &ctx.device,
            &self.bind_group_layout,
            &self.uniform_buffer,
            &self._texture_view,
            &self.sampler,
        );
        Ok(())
    }

    /// Check if the shader file changed; if so, rebuild the pipeline.
    ///
    /// Only active in debug builds — in release the shader is compiled once.
    pub fn hot_reload_if_needed(&mut self, ctx: &GpuContext) {
        #[cfg(debug_assertions)]
        {
            let Ok(meta) = std::fs::metadata(&self.shader_watcher.path) else {
                return;
            };
            let Ok(mtime) = meta.modified() else { return };
            if mtime <= self.shader_watcher.last_modified {
                return;
            }
            self.shader_watcher.last_modified = mtime;
            log::info!("🔄 Shader changed — reloading pipeline");

            match Self::build_pipeline(ctx, &self.bind_group_layout, &self.shader_path) {
                Ok(p) => {
                    self.pipeline = p;
                    log::info!("✅ Shader reloaded successfully");
                }
                Err(e) => {
                    log::error!("❌ Shader reload failed: {e}");
                    // Keep the old pipeline — don't crash.
                }
            }
        }
    }

    /// Upload the latest `AppState` to the GPU uniform buffer.
    ///
    /// Call this once per frame before `begin_frame`.
    pub fn update_uniforms(&self, ctx: &GpuContext, state: &AppState) {
        let uniforms = GpuUniforms::from_state(state);
        ctx.queue
            .write_buffer(&self.uniform_buffer, 0, cast_slice(&[uniforms]));
    }

    /// Draw the image quad into `target_view`.
    ///
    /// The caller is responsible for acquiring the surface texture and
    /// creating the encoder. This allows the `app` crate to add further
    /// passes (egui) to the same encoder before submitting.
    pub fn draw_image_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
    ) {
        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("image_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.08,
                        g: 0.08,
                        b: 0.08,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(0, &self.bind_group, &[]);
        rpass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        rpass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        rpass.draw_indexed(0..QUAD_INDICES.len() as u32, 0, 0..1);
    }

    // ── Private helpers ───────────────────────────────────────────────────

    fn create_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform_buffer: &wgpu::Buffer,
        texture_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("image_bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    fn build_pipeline(
        ctx: &GpuContext,
        bind_group_layout: &wgpu::BindGroupLayout,
        shader_path: &std::path::Path,
    ) -> Result<wgpu::RenderPipeline> {
        let shader_source = std::fs::read_to_string(shader_path)
            .with_context(|| format!("read shader {:?}", shader_path))?;

        let shader = ctx
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("image_shader"),
                source: wgpu::ShaderSource::Wgsl(shader_source.into()),
            });

        let pipeline_layout = ctx
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("image_pipeline_layout"),
                bind_group_layouts: &[bind_group_layout],
                push_constant_ranges: &[],
            });

        let pipeline = ctx
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("image_pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: "vs_main",
                    buffers: &[Vertex::LAYOUT],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: "fs_main",
                    targets: &[Some(wgpu::ColorTargetState {
                        format: ctx.surface_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            });

        Ok(pipeline)
    }
}
