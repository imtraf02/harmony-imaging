//! Uniform buffer layout — the data sent to the GPU every frame.
//!
//! `GpuUniforms` must mirror the `Uniforms` struct in `image.wgsl` exactly,
//! including padding. Bytemuck's `Pod` derive enforces `repr(C)` safety.

use bytemuck::{Pod, Zeroable};
use harmony_core::{AppState, ImageAdjustments};

/// The uniform block uploaded each frame.
///
/// std140 layout notes:
/// - vec4 / mat4 → 16-byte aligned
/// - f32 → 4-byte aligned
/// - structs padded to their largest member's alignment
///
/// Total size must be a multiple of 16 bytes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct GpuUniforms {
    /// Model-view matrix for pan / zoom (column-major).
    pub transform: [[f32; 4]; 4],

    // ── Image adjustments ─────────────────────────────────────────────────
    pub exposure: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    // 8 × f32 = 32 bytes, 16-byte aligned ✓
}

impl GpuUniforms {
    pub fn from_state(state: &AppState) -> Self {
        let mat = state.view.to_matrix();
        let adj: ImageAdjustments = state.adjustments;

        Self {
            transform: mat.to_cols_array_2d(),
            exposure: adj.exposure,
            highlights: adj.highlights,
            shadows: adj.shadows,
            whites: adj.whites,
            blacks: adj.blacks,
            contrast: adj.contrast,
            saturation: adj.saturation,
            temperature: adj.temperature,
        }
    }
}
