//! # ui
//!
//! The UI layer for Harmony RAW.
//!
//! Responsibilities:
//! * Build egui panel trees every frame (stateless from egui's perspective).
//! * Read from and write to `AppState`.
//! * Handle mouse / keyboard events that map to viewport actions (pan, zoom).
//!
//! This crate does NOT touch wgpu, winit, or any rendering API. It only
//! produces `egui::FullOutput` which the `app` crate feeds into `egui-wgpu`.

pub mod develop_panel;
pub mod fps_counter;
pub mod file_browser;

pub use develop_panel::DevelopPanel;
pub use fps_counter::FpsCounter;
pub use file_browser::FileBrowser;
