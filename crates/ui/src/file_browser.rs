use std::path::{Path, PathBuf};
use std::fs;

use egui::{Context, Window, ScrollArea, RichText};

pub struct FileBrowser {
    pub is_open: bool,
    pub current_dir: PathBuf,
    pub selected_path: Option<PathBuf>,
}

impl Default for FileBrowser {
    fn default() -> Self {
        Self {
            is_open: false,
            current_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")),
            selected_path: None,
        }
    }
}

impl FileBrowser {
    pub fn open(&mut self) {
        self.is_open = true;
        self.selected_path = None;
    }

    pub fn show(&mut self, ctx: &Context) -> Option<PathBuf> {
        let mut result = None;

        if !self.is_open {
            return None;
        }

        let mut close = false;

        Window::new("Import Image")
            .collapsible(false)
            .resizable(true)
            .default_size([600.0, 400.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("⬆ Up").clicked() {
                        if let Some(parent) = self.current_dir.parent() {
                            self.current_dir = parent.to_path_buf();
                        }
                    }
                    ui.label(self.current_dir.display().to_string());
                });

                ui.separator();

                ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    if let Ok(entries) = fs::read_dir(&self.current_dir) {
                        let mut paths: Vec<_> = entries.filter_map(|e| e.ok()).collect();
                        paths.sort_by_key(|dir| {
                            let path = dir.path();
                            (!path.is_dir(), path.file_name().unwrap_or_default().to_owned())
                        });

                        for entry in paths {
                            let path = entry.path();
                            let is_dir = path.is_dir();
                            let name = path.file_name().unwrap_or_default().to_string_lossy();

                            if is_dir {
                                if ui.selectable_label(false, format!("📁 {}", name)).clicked() {
                                    self.current_dir = path;
                                }
                            } else {
                                // Filter extensions
                                let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
                                if ["jpg", "jpeg", "png", "tif", "tiff", "webp", "nef", "cr2", "cr3", "arw", "raf", "orf", "dng"].contains(&ext.as_str()) {
                                    let is_selected = self.selected_path == Some(path.clone());
                                    if ui.selectable_label(is_selected, format!("🖼 {}", name)).clicked() {
                                        self.selected_path = Some(path.clone());
                                    }
                                }
                            }
                        }
                    } else {
                        ui.label(RichText::new("Permission denied or directory not found.").color(egui::Color32::RED));
                    }
                });

                ui.separator();

                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    
                    let mut is_import_disabled = self.selected_path.is_none();
                    if ui.add_enabled(!is_import_disabled, egui::Button::new("Import")).clicked() {
                        result = self.selected_path.clone();
                        close = true;
                    }
                });
            });

        if close {
            self.is_open = false;
        }

        result
    }
}
