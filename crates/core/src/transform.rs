//! Viewport transform — pan and zoom state for the image canvas.
//!
//! The renderer uses this to build a model-view matrix that is passed as part
//! of the uniform buffer. The UI crate handles mouse/touch events and writes
//! back here via `AppState`.

use glam::{Mat4, Vec2};

/// 2-D viewport transform: translation + uniform scale (no rotation).
#[derive(Debug, Clone, Copy)]
pub struct ViewTransform {
    /// Pan offset in normalised device coordinates (-1..1).
    pub offset: Vec2,

    /// Zoom level. 1.0 = fit to window, 2.0 = 200%, etc.
    pub zoom: f32,
}

impl Default for ViewTransform {
    fn default() -> Self {
        Self {
            offset: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl ViewTransform {
    pub const MIN_ZOOM: f32 = 0.1;
    pub const MAX_ZOOM: f32 = 32.0;

    /// Zoom toward a point in NDC space (e.g. the mouse cursor position).
    pub fn zoom_toward(&mut self, factor: f32, pivot_ndc: Vec2) {
        let new_zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        // Adjust offset so the pivot point stays fixed on screen.
        let scale_delta = new_zoom / self.zoom;
        self.offset = pivot_ndc + (self.offset - pivot_ndc) * scale_delta;
        self.zoom = new_zoom;
    }

    /// Pan by a delta in NDC space.
    pub fn pan(&mut self, delta_ndc: Vec2) {
        self.offset += delta_ndc;
    }

    /// Build the 4×4 model matrix sent to the vertex shader.
    ///
    /// The image quad always spans [-1, 1] in both axes. Scaling by `zoom`
    /// and translating by `offset` implements pan/zoom in a single matrix.
    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_translation(self.offset.extend(0.0))
            * Mat4::from_scale(glam::Vec3::splat(self.zoom))
    }

    /// Reset to identity (fit-to-screen).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
