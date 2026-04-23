//! Application state.
//!
//! `AppState` is the single source of truth for all user-adjustable parameters.
//! It is written by the UI layer and read by the renderer every frame.
//!
//! The `ImageAdjustments` struct maps 1-to-1 with the uniform buffer layout
//! expected by the fragment shader. `bytemuck` lets us cast it to `&[u8]`
//! for a zero-copy GPU upload.

use bytemuck::{Pod, Zeroable};

/// Top-level application state.
///
/// Extend this as features are added (histogram data, metadata, open file
/// path, undo stack, …). Keep it cheap to clone so the renderer can take a
/// snapshot without locking.
#[derive(Debug, Clone)]
pub struct AppState {
    /// All tone/color adjustments controlled by the UI sliders.
    pub adjustments: ImageAdjustments,

    /// Viewport transform (pan / zoom).
    pub view: crate::ViewTransform,

    /// Path of the currently loaded image (None = test texture).
    pub image_path: Option<std::path::PathBuf>,

    /// When true the renderer should reload shaders from disk.
    pub reload_shaders: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            adjustments: ImageAdjustments::default(),
            view: crate::ViewTransform::default(),
            image_path: None,
            reload_shaders: false,
        }
    }
}

/// Image adjustment parameters that are uploaded to the GPU as a uniform buffer
/// every frame.
///
/// **Layout rules** — must satisfy `wgpu` / `naga` std140 alignment:
/// * each `f32` field is 4 bytes and 4-byte aligned.
/// * the struct must be padded to a multiple of 16 bytes.
///
/// `repr(C)` + `Pod`/`Zeroable` from `bytemuck` give us safe GPU casts.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ImageAdjustments {
    /// Exposure in EV stops. Range: -4.0 … +4.0. Applied as `2^exposure`.
    pub exposure: f32,

    /// Highlights recovery. Range: -1.0 … 0.0.
    pub highlights: f32,

    /// Shadow lift. Range: 0.0 … 1.0.
    pub shadows: f32,

    /// White point. Range: 0.5 … 2.0.
    pub whites: f32,

    /// Black point. Range: -0.5 … 0.5.
    pub blacks: f32,

    /// Contrast. Range: -1.0 … 1.0.
    pub contrast: f32,

    /// Saturation multiplier. 0 = grayscale, 1 = unchanged, 2 = double.
    pub saturation: f32,

    /// Temperature shift (blue–orange). Range: -1.0 … 1.0.
    pub temperature: f32,
    // Padding to reach 16-byte multiple (8 × f32 = 32 bytes, already aligned).
    // If you add fields, keep total size a multiple of 16.
}

impl Default for ImageAdjustments {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 1.0,
            blacks: 0.0,
            contrast: 0.0,
            saturation: 1.0,
            temperature: 0.0,
        }
    }
}
