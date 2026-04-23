//! # raw_engine
//!
//! RAW image decoding and demosaicing pipeline.
//!
//! ## Current state
//! This crate is a well-architected placeholder. It defines the public API
//! that `app` and `renderer` will call, and provides a software fallback
//! (reading JPEG/PNG via `image`) so the rest of the application compiles
//! and runs without LibRaw.
//!
//! ## Future work
//! 1. Add `libraw-sys` bindings (or a safe `libraw` wrapper crate).
//! 2. Implement `RawDecoder::decode_libraw()`.
//! 3. Output `f16` pixels (half-float) for 16-bit precision on the GPU.
//! 4. Move demosaicing / lens correction into compute shaders.

pub mod decode;
pub mod pipeline;

pub use decode::{DecodedImage, RawDecoder};
pub use pipeline::RawPipeline;
