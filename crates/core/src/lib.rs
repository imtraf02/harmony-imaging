//! # core
//!
//! Shared types, error definitions, and application state for Harmony RAW.
//!
//! This crate is a dependency of every other crate in the workspace. It must
//! remain small and free of heavy dependencies so that the compile graph stays
//! clean. No GPU code, no UI code — just plain Rust types.

pub mod error;
pub mod state;
pub mod transform;

pub use error::HarmonyError;
pub use state::{AppState, ImageAdjustments};
pub use transform::ViewTransform;
