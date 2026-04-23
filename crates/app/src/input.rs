//! Input handling utilities.
//!
//! Kept in its own module so `main.rs` stays focused on the render loop.
//! As the editor grows (gesture recognisers, key-binding config, etc.) this
//! module expands independently.

/// Convert a scroll delta to a zoom factor.
///
/// `lines` = scroll lines (positive = zoom in).
/// Returns a multiplier suitable for `ViewTransform::zoom_toward`.
pub fn scroll_to_zoom(lines: f32) -> f32 {
    // 10 % zoom per scroll step, clamped to a sane range.
    let factor = 1.0 + lines.clamp(-10.0, 10.0) * 0.10;
    factor.clamp(0.5, 2.0)
}
