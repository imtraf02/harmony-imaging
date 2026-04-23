//! The software RAW processing pipeline.
//!
//! In a full implementation this would perform:
//! * Black-level subtraction
//! * Lens shading correction
//! * Demosaicing (Bayer → RGB)
//! * Colour matrix multiplication (camera → XYZ → sRGB)
//! * Noise reduction
//!
//! These steps are CPU-side preprocessing before the image is handed to the
//! GPU as a texture. GPU-side adjustments (exposure, tone curve, etc.) happen
//! in `image.wgsl`.

/// Placeholder pipeline — no-op for now.
pub struct RawPipeline;

impl RawPipeline {
    pub fn new() -> Self {
        Self
    }

    /// Apply CPU-side corrections to a decoded image.
    ///
    /// Currently a no-op. When implemented, this will modify `pixels` in place.
    pub fn process(&self, pixels: &mut [u8], width: u32, height: u32) {
        let _ = (pixels, width, height); // suppress unused warnings
    }
}

impl Default for RawPipeline {
    fn default() -> Self {
        Self::new()
    }
}
