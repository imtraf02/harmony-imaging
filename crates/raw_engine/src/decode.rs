//! RAW / image file decoding.

use anyhow::{Context as _, Result};


/// A decoded image ready to be uploaded to the GPU.
pub struct DecodedImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA8 pixel data (sRGB encoded, as expected by `texture.rs`).
    pub pixels: Vec<u8>,
    /// Camera model string (from EXIF, when available).
    pub camera: Option<String>,
    /// ISO, shutter, aperture (future: parsed from EXIF).
    pub iso: Option<u32>,
}

/// Decodes a file from disk.
///
/// Currently supports JPEG and PNG via the `image` crate.
/// When LibRaw is integrated, `.NEF`, `.CR2`, `.ARW`, etc. will be handled
/// by `decode_libraw()` and demosaiced to linear-light RGBA16.
pub struct RawDecoder;

impl RawDecoder {
    /// Decode any supported file format.
    ///
    /// Dispatch order:
    /// 1. If extension is a known RAW format → `decode_libraw` (not yet impl)
    /// 2. Otherwise → `decode_standard`
    pub fn decode(path: &std::path::Path) -> Result<DecodedImage> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        match ext.as_str() {
            "nef" | "cr2" | "cr3" | "arw" | "raf" | "orf" | "dng" => {
                log::warn!(
                    "LibRaw not yet integrated. Falling back to standard decoder for {:?}.",
                    path
                );
                Self::decode_standard(path)
            }
            _ => Self::decode_standard(path),
        }
    }

    /// Decode JPEG / PNG / TIFF / WebP via the `image` crate.
    fn decode_standard(path: &std::path::Path) -> Result<DecodedImage> {
        let img = image::open(path)
            .with_context(|| format!("open {:?}", path))?
            .to_rgba8();
        let (width, height) = img.dimensions();
        Ok(DecodedImage {
            width,
            height,
            pixels: img.into_raw(),
            camera: None,
            iso: None,
        })
    }

    // Future: decode with LibRaw and return linear-light f16 pixels.
    // fn decode_libraw(path: &Path) -> Result<DecodedImage> { … }
}
