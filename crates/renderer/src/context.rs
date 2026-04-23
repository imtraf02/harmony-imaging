//! GPU context: wgpu instance → adapter → device + queue.
//!
//! `GpuContext` is created once at startup and lives for the duration of the
//! process. It holds the `wgpu::Surface` so that the swapchain can be
//! (re-)configured when the window is resized.

use anyhow::{Context as _, Result};
use harmony_core::HarmonyError;
use wgpu::SurfaceTarget;

/// Everything needed to submit GPU work.
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub surface_format: wgpu::TextureFormat,
}

impl GpuContext {
    /// Initialise wgpu and configure the surface.
    ///
    /// This function blocks the calling thread using `pollster` — it is only
    /// called once at startup so blocking is acceptable.
    pub fn new(
        window: std::sync::Arc<winit::window::Window>,
        width: u32,
        height: u32,
    ) -> Result<Self> {
        // ── Instance ────────────────────────────────────────────────────────
        // Prefer Vulkan on Linux (NixOS), fall back through the default list.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY | wgpu::Backends::GL,
            // Vulkan validation layers when RUST_LOG=wgpu_hal=debug
            dx12_shader_compiler: wgpu::Dx12Compiler::default(),
            ..Default::default()
        });

        // ── Surface ─────────────────────────────────────────────────────────
        // Safety: the window Arc keeps the handle alive at least as long as
        // the surface.
        let surface = instance
            .create_surface(SurfaceTarget::Window(Box::new(window)))
            .context("create wgpu surface")?;

        // ── Adapter ─────────────────────────────────────────────────────────
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or(HarmonyError::NoAdapter)?;

        log::info!(
            "GPU adapter: {} ({:?})",
            adapter.get_info().name,
            adapter.get_info().backend
        );

        // ── Device & Queue ───────────────────────────────────────────────────
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("harmony_device"),
                required_features: wgpu::Features::empty(),
                // Require at most what a mid-range GPU from 2018 supports.
                required_limits: wgpu::Limits::default(),
            },
            None, // trace path
        ))
        .context("request wgpu device")?;

        // ── Surface configuration ────────────────────────────────────────────
        let surface_caps = surface.get_capabilities(&adapter);

        // Prefer sRGB surface for correct colour reproduction.
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            // Mailbox = low latency, Fifo = vsync. Fall back gracefully.
            present_mode: if surface_caps
                .present_modes
                .contains(&wgpu::PresentMode::Mailbox)
            {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::Fifo
            },
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface,
            surface_config,
            surface_format,
        })
    }

    /// Reconfigure the surface after a window resize.
    pub fn resize(&mut self, new_width: u32, new_height: u32) {
        if new_width == 0 || new_height == 0 {
            return; // minimised — skip
        }
        self.surface_config.width = new_width;
        self.surface_config.height = new_height;
        self.surface.configure(&self.device, &self.surface_config);
        log::debug!("Surface resized to {}×{}", new_width, new_height);
    }
}
