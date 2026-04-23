//! # renderer
//!
//! GPU rendering subsystem for Harmony RAW.
//!
//! ## Architecture
//!
//! ```text
//! GpuContext          — wgpu instance / adapter / device / queue
//!   └─ ImageRenderer  — pipeline, uniform buffer, texture, sampler
//!         └─ draw()   — called every frame with the latest AppState
//! ```
//!
//! The `renderer` crate knows nothing about windowing (winit) or UI (egui).
//! The `app` crate wires them together.

pub mod context;
pub mod image_renderer;
pub mod texture;
pub mod uniforms;
pub mod vertex;

pub use context::GpuContext;
pub use image_renderer::ImageRenderer;
