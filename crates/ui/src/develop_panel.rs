//! Develop panel — the right-hand column of adjustment sliders.
//!
//! `DevelopPanel::show()` is called every frame. It mutates `AppState` in
//! place and returns `true` if anything changed (so the caller can decide
//! whether to trigger a re-render in the future, though for now we render
//! every frame unconditionally).

use core::AppState;
use egui::{Context, RichText, Slider, Ui};

/// Stateless struct; all persistent state lives in `AppState`.
pub struct DevelopPanel;

impl DevelopPanel {
    /// Draw the full develop panel into the egui context.
    ///
    /// Returns `true` if any adjustment value was changed this frame.
    pub fn show(
        ctx: &Context,
        state: &mut AppState,
        fps: f32,
        file_browser: &mut crate::FileBrowser,
    ) -> bool {
        let mut changed = false;

        egui::SidePanel::right("develop_panel")
            .resizable(false)
            .min_width(240.0)
            .show(ctx, |ui| {
                ui.set_min_width(240.0);

                // ── Header ────────────────────────────────────────────────
                ui.add_space(8.0);
                ui.label(
                    RichText::new("◆ HARMONY RAW")
                        .strong()
                        .size(13.0)
                        .color(egui::Color32::from_rgb(220, 180, 100)),
                );
                ui.label(
                    RichText::new("Develop")
                        .size(11.0)
                        .color(egui::Color32::GRAY),
                );
                ui.separator();

                // ── Tone ──────────────────────────────────────────────────
                changed |= Self::section(
                    ui,
                    "TONE",
                    |ui, state| {
                        let mut any = false;
                        any |= slider(
                            ui,
                            "Exposure",
                            &mut state.adjustments.exposure,
                            -4.0..=4.0,
                            "EV",
                        );
                        any |= slider(
                            ui,
                            "Highlights",
                            &mut state.adjustments.highlights,
                            -1.0..=0.0,
                            "",
                        );
                        any |= slider(ui, "Shadows", &mut state.adjustments.shadows, 0.0..=1.0, "");
                        any |= slider(ui, "Whites", &mut state.adjustments.whites, 0.5..=2.0, "");
                        any |= slider(ui, "Blacks", &mut state.adjustments.blacks, -0.5..=0.5, "");
                        any |= slider(
                            ui,
                            "Contrast",
                            &mut state.adjustments.contrast,
                            -1.0..=1.0,
                            "",
                        );
                        any
                    },
                    state,
                );

                // ── Color ──────────────────────────────────────────────────
                changed |= Self::section(
                    ui,
                    "COLOUR",
                    |ui, state| {
                        let mut any = false;
                        any |= slider(
                            ui,
                            "Saturation",
                            &mut state.adjustments.saturation,
                            0.0..=2.0,
                            "",
                        );
                        any |= slider(
                            ui,
                            "Temperature",
                            &mut state.adjustments.temperature,
                            -1.0..=1.0,
                            "",
                        );
                        any
                    },
                    state,
                );

                // ── Reset ─────────────────────────────────────────────────
                ui.separator();
                if ui
                    .add_sized([ui.available_width(), 28.0], egui::Button::new("Reset All"))
                    .clicked()
                {
                    state.adjustments = core::ImageAdjustments::default();
                    changed = true;
                }

                // ── Viewport info ─────────────────────────────────────────
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Zoom  {:.0}%    FPS  {:.0}",
                        state.view.zoom * 100.0,
                        fps,
                    ))
                    .size(10.0)
                    .color(egui::Color32::DARK_GRAY),
                );

                // ── Hot-reload button (debug only) ─────────────────────────
                #[cfg(debug_assertions)]
                {
                    ui.separator();
                    if ui.small_button("🔄 Reload Shaders").clicked() {
                        state.reload_shaders = true;
                    }
                }

                ui.add_space(8.0);
            });

        // ── Top bar ───────────────────────────────────────────────────────
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Harmony RAW").strong());
                ui.separator();

                if ui.button("Import...").clicked() {
                    file_browser.open();
                }

                ui.separator();

                if let Some(path) = &state.image_path {
                    ui.label(
                        RichText::new(
                            path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("unknown"),
                        )
                        .size(11.0),
                    );
                } else {
                    ui.label(RichText::new("Test Pattern").size(11.0).italics());
                }
            });
        });

        if let Some(path) = file_browser.show(ctx) {
            state.image_path = Some(path);
            changed = true;
        }

        changed
    }

    /// Helper: collapsing section with a title.
    fn section<F>(ui: &mut Ui, title: &str, body: F, state: &mut AppState) -> bool
    where
        F: FnOnce(&mut Ui, &mut AppState) -> bool,
    {
        let mut changed = false;
        egui::CollapsingHeader::new(RichText::new(title).strong().size(10.0))
            .default_open(true)
            .show(ui, |ui| {
                ui.add_space(2.0);
                changed = body(ui, state);
                ui.add_space(4.0);
            });
        changed
    }
}

/// A single labelled slider row.
fn slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized(
            [80.0, 16.0],
            egui::Label::new(RichText::new(label).size(11.0)),
        );
        let resp = ui.add(
            Slider::new(value, range)
                .suffix(suffix)
                .fixed_decimals(2)
                .clamp_to_range(true)
                .smart_aim(true),
        );
        resp.changed()
    })
    .inner
}
