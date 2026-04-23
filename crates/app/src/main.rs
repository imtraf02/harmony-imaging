//! # Harmony RAW — main entry point
//!
//! ## Architecture overview
//!
//! ```text
//! main()
//!  └─ HarmonyApp (winit ApplicationHandler)
//!       └─ ActiveApp
//!            ├─ GpuContext      ← wgpu instance / adapter / device / surface
//!            ├─ ImageRenderer   ← wgpu pipeline, uniform buffer, image texture
//!            ├─ egui::Context   ← immediate-mode UI state
//!            ├─ egui_winit      ← translates winit events → egui input
//!            ├─ egui_wgpu       ← renders egui tessellation onto wgpu surface
//!            ├─ AppState        ← single source of truth (adjustments, view)
//!            └─ FpsCounter      ← rolling frame-rate tracker
//! ```
//!
//! Frame loop (per RedrawRequested):
//!   1. Collect egui input (egui_winit)
//!   2. Run egui UI (DevelopPanel → mutates AppState)
//!   3. Tessellate egui shapes
//!   4. Upload uniform buffer (AppState → GPU)
//!   5. Acquire swapchain image
//!   6. Encode image pass  (wgsl shader, fullscreen quad)
//!   7. Encode egui pass   (composite UI on top)
//!   8. Submit + present
//!
//! No Tauri, no WebView, no JavaScript.

mod input;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use egui_winit::State as EguiWinitState;
use winit::{
    dpi::PhysicalSize,
    event::{ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    window::{Window, WindowBuilder, WindowId},
};

use core::AppState;
use renderer::{GpuContext, ImageRenderer};
use ui::{DevelopPanel, FpsCounter};

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("harmony=info,wgpu=warn,naga=warn"),
    )
    .init();

    log::info!("Starting Harmony RAW");

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll); // render every frame

    let mut app = ActiveApp::new(&event_loop)?;

    event_loop.run(move |event, event_loop_window_target| {
        match event {
            Event::WindowEvent { event, .. } => {
                // Offer the event to egui first. If egui consumes it (e.g. slider
                // drag), don't forward it to the viewport pan/zoom handler.
                let egui_response = app.egui_winit.on_window_event(&app.window, &event);
                let egui_consumed = egui_response.consumed;

                match &event {
                    WindowEvent::CloseRequested => {
                        log::info!("Window close requested — exiting");
                        event_loop_window_target.exit();
                    }
                    WindowEvent::Resized(size) => {
                        app.gpu.resize(size.width, size.height);
                    }
                    WindowEvent::RedrawRequested => {
                        if let Err(e) = app.render() {
                            log::error!("Render error: {e:#}");
                            event_loop_window_target.exit();
                        }
                    }
                    WindowEvent::MouseWheel { delta, .. } if !egui_consumed => {
                        let lines = match delta {
                            MouseScrollDelta::LineDelta(_, y) => *y,
                            MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 30.0,
                        };
                        let factor = input::scroll_to_zoom(lines);
                        let pivot = app.cursor_ndc();
                        app.state.view.zoom_toward(factor, pivot);
                    }
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        button: MouseButton::Left,
                        ..
                    } if !egui_consumed => {
                        app.drag_start = Some(app.cursor_pos);
                    }
                    WindowEvent::MouseInput {
                        state: ElementState::Released,
                        button: MouseButton::Left,
                        ..
                    } => {
                        app.drag_start = None;
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        let new_pos = glam::Vec2::new(position.x as f32, position.y as f32);
                        if !egui_consumed {
                            if let Some(start) = app.drag_start {
                                let size = app.window.inner_size();
                                let delta = new_pos - start;
                                let delta_ndc = glam::Vec2::new(
                                    delta.x / size.width as f32 * 2.0,
                                    -delta.y / size.height as f32 * 2.0,
                                );
                                app.state.view.pan(delta_ndc);
                                app.drag_start = Some(new_pos);
                            }
                        }
                        app.cursor_pos = new_pos;
                    }
                    WindowEvent::KeyboardInput { event, .. } if !egui_consumed => {
                        use winit::keyboard::{KeyCode, PhysicalKey};
                        if event.state == ElementState::Pressed {
                            match event.physical_key {
                                PhysicalKey::Code(KeyCode::Digit0) => {
                                    app.state.view.reset();
                                }
                                PhysicalKey::Code(KeyCode::Equal) => {
                                    app.state.view.zoom_toward(1.2, glam::Vec2::ZERO);
                                }
                                PhysicalKey::Code(KeyCode::Minus) => {
                                    app.state.view.zoom_toward(0.8, glam::Vec2::ZERO);
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Event::AboutToWait => {
                app.window.request_redraw();
            }
            _ => {}
        }
    })?;

    Ok(())
}

// ── Active application state ──────────────────────────────────────────────────

struct ActiveApp {
    window: Arc<Window>,
    gpu: GpuContext,
    image_renderer: ImageRenderer,

    egui_ctx: egui::Context,
    egui_winit: EguiWinitState,
    egui_renderer: egui_wgpu::Renderer,

    state: AppState,
    loaded_image_path: Option<PathBuf>,
    fps: FpsCounter,

    cursor_pos: glam::Vec2,
    drag_start: Option<glam::Vec2>,

    file_browser: ui::FileBrowser,
}

impl ActiveApp {
    fn new(event_loop: &EventLoopWindowTarget<()>) -> Result<Self> {
        // ── Window ────────────────────────────────────────────────────────
        let window = WindowBuilder::new()
            .with_title("Harmony RAW")
            .with_inner_size(PhysicalSize::new(1440u32, 900u32))
            .build(event_loop)?;
        let window = Arc::new(window);
        let PhysicalSize { width, height } = window.inner_size();

        // ── GPU ───────────────────────────────────────────────────────────
        let gpu = GpuContext::new(Arc::clone(&window), width, height)?;

        // ── Renderer ──────────────────────────────────────────────────────
        let shader_path = resolve_shader_path();
        log::info!("Loading shader from: {}", shader_path.display());
        let image_renderer = ImageRenderer::new(&gpu, shader_path)?;

        // ── egui ──────────────────────────────────────────────────────────
        let egui_ctx = egui::Context::default();
        configure_egui_style(&egui_ctx);

        let egui_winit = EguiWinitState::new(
            egui_ctx.clone(),
            egui_ctx.viewport_id(),
            &*window,
            Some(window.scale_factor() as f32),
            None,
        );

        // egui_wgpu::Renderer composites egui on top of the wgpu surface.
        let egui_renderer = egui_wgpu::Renderer::new(
            &gpu.device,
            gpu.surface_format,
            None, // no depth buffer
            1,    // MSAA samples
        );

        Ok(Self {
            window,
            gpu,
            image_renderer,
            egui_ctx,
            egui_winit,
            egui_renderer,
            state: AppState::default(),
            loaded_image_path: None,
            fps: FpsCounter::default(),
            cursor_pos: glam::Vec2::ZERO,
            drag_start: None,
            file_browser: ui::FileBrowser::default(),
        })
    }

    /// Full frame: egui → uniforms → image pass → egui pass → present.
    fn render(&mut self) -> Result<()> {
        self.fps.tick();

        // ── Hot-reload shaders (debug only) ───────────────────────────────
        if self.state.reload_shaders {
            self.state.reload_shaders = false;
        }
        self.image_renderer.hot_reload_if_needed(&self.gpu);

        // ── Load new image if changed ─────────────────────────────────────
        if self.state.image_path != self.loaded_image_path {
            if let Some(path) = &self.state.image_path {
                log::info!("Loading new image: {}", path.display());
                match raw_engine::RawDecoder::decode(path) {
                    Ok(decoded) => {
                        if let Err(e) = self.image_renderer.replace_texture_from_rgba8(
                            &self.gpu,
                            decoded.width,
                            decoded.height,
                            &decoded.pixels,
                        ) {
                            log::error!("Failed to upload image to GPU: {}", e);
                        }
                    }
                    Err(e) => {
                        log::error!("Failed to load image {}: {}", path.display(), e);
                    }
                }
            }
            self.loaded_image_path = self.state.image_path.clone();
        }

        // ── 1. Build egui frame ───────────────────────────────────────────
        let raw_input = self.egui_winit.take_egui_input(&self.window);
        let full_output = self.egui_ctx.run(raw_input, |ctx| {
            DevelopPanel::show(ctx, &mut self.state, self.fps.fps(), &mut self.file_browser);
        });
        self.egui_winit
            .handle_platform_output(&self.window, full_output.platform_output.clone());

        let clipped_primitives = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        let screen_desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [
                self.gpu.surface_config.width,
                self.gpu.surface_config.height,
            ],
            pixels_per_point: full_output.pixels_per_point,
        };

        // ── 2. Upload uniforms ────────────────────────────────────────────
        self.image_renderer.update_uniforms(&self.gpu, &self.state);

        // ── 3. Acquire swapchain image ────────────────────────────────────
        let surface_texture = match self.gpu.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                // Window was resized while we were building the frame.
                let s = self.window.inner_size();
                self.gpu.resize(s.width, s.height);
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };
        let surface_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // ── 4. Command encoder ────────────────────────────────────────────
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame_encoder"),
            });

        // ── 5. Image render pass ──────────────────────────────────────────
        self.image_renderer
            .draw_image_pass(&mut encoder, &surface_view);

        // ── 6. egui texture uploads (new/changed textures) ────────────────
        for (id, delta) in &full_output.textures_delta.set {
            self.egui_renderer
                .update_texture(&self.gpu.device, &self.gpu.queue, *id, delta);
        }
        self.egui_renderer.update_buffers(
            &self.gpu.device,
            &self.gpu.queue,
            &mut encoder,
            &clipped_primitives,
            &screen_desc,
        );

        // ── 7. egui render pass (composite UI on top of image) ────────────
        {
            let mut ui_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surface_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load, // keep image pixels
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.egui_renderer
                .render(&mut ui_pass, &clipped_primitives, &screen_desc);
        }

        // ── 8. Submit and present ─────────────────────────────────────────
        self.gpu.queue.submit(std::iter::once(encoder.finish()));
        surface_texture.present();

        // Free egui textures that were deleted this frame.
        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        Ok(())
    }

    /// Current cursor position in NDC space [-1 .. 1].
    fn cursor_ndc(&self) -> glam::Vec2 {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return glam::Vec2::ZERO;
        }
        glam::Vec2::new(
            self.cursor_pos.x / size.width as f32 * 2.0 - 1.0,
            -(self.cursor_pos.y / size.height as f32 * 2.0 - 1.0),
        )
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Configure the egui visual style to match a dark photo editor aesthetic.
fn configure_egui_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    // Panel background: near-black, matching Lightroom / Capture One
    visuals.panel_fill = egui::Color32::from_rgb(24, 24, 24);
    visuals.window_fill = egui::Color32::from_rgb(30, 30, 30);
    visuals.extreme_bg_color = egui::Color32::from_rgb(15, 15, 15);
    // Accent colour: warm amber (complements photo editing)
    visuals.selection.bg_fill = egui::Color32::from_rgb(200, 140, 40);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.slider_width = 120.0;
    ctx.set_style(style);
}

/// Resolve the WGSL shader path at runtime.
///
/// Priority:
/// 1. `HARMONY_SHADER_PATH` environment variable
/// 2. Walk up from CWD until `crates/shaders/image.wgsl` is found
///    (handles `cargo run` from any directory within the workspace)
fn resolve_shader_path() -> PathBuf {
    // 1. Environment override (useful for packaged installs).
    if let Ok(p) = std::env::var("HARMONY_SHADER_PATH") {
        let path = PathBuf::from(p);
        if path.exists() {
            return path;
        }
        log::warn!("HARMONY_SHADER_PATH set but not found: {}", path.display());
    }

    // 2. Walk up from CWD.
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    for _ in 0..8 {
        let candidate = dir.join("crates/shaders/image.wgsl");
        if candidate.exists() {
            return candidate;
        }
        match dir.parent() {
            Some(p) => dir = p.to_owned(),
            None => break,
        }
    }

    // 3. Walk up from exe path (for installed binaries).
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.clone();
        for _ in 0..8 {
            dir.pop();
            let candidate = dir.join("crates/shaders/image.wgsl");
            if candidate.exists() {
                return candidate;
            }
        }
    }

    panic!(
        "Cannot find crates/shaders/image.wgsl.\n\
         Run `cargo run -p app` from the harmony/ workspace root, \
         or set the HARMONY_SHADER_PATH environment variable."
    );
}
