//! Application-level error types.
//!
//! Library crates (renderer, raw_engine, …) expose their own error enums and
//! convert into `HarmonyError` at the boundary so the `app` crate always works
//! with a single error type.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum HarmonyError {
    #[error("GPU adapter not found — no compatible Vulkan/Metal/DX12 device")]
    NoAdapter,

    #[error("Surface incompatible with chosen adapter")]
    SurfaceIncompatible,

    #[error("GPU device request failed: {0}")]
    DeviceRequest(#[from] wgpu::RequestDeviceError),

    #[error("Shader compilation error: {0}")]
    ShaderCompilation(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image decode error: {0}")]
    ImageDecode(String),

    #[error("RAW decode error: {0}")]
    RawDecode(String),
}

// Re-export wgpu's RequestDeviceError so downstream crates don't need to depend
// on wgpu just to name the error variant.
pub use wgpu::RequestDeviceError;
