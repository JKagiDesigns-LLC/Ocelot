//! Ocelot application state and UI widgets.

use eframe::egui;
use ocelot_core::Buffer;

/// Top-level Ocelot application state.
pub struct OcelotApp {
    buffer: Buffer,
    /// Current theme identifier (placeholder until theme engine arrives).
    theme: String,
    /// Status bar text shown at the bottom of the window.
    status: String,
}

impl Default for OcelotApp {
    fn default() -> Self {
        Self::new()
    }
}

impl OcelotApp {
    /// Create a new app with a welcome buffer.
    pub fn new() -> Self {
        Self {
            buffer: Buffer::new("// Ocelot\n// A fast, native code editor.\n"),
            theme: "dark".to_string(),
            status: "Ready".to_string(),
        }
    }

    /// Render the full application UI inside an egui context.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::top("menu_bar").show_inside(ui, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        self.buffer = Buffer::new("");
                        self.status = "New file".to_string();
                    }
                    if ui.button("Open").clicked() {
                        self.status = "Open not yet implemented".to_string();
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Toggle theme").clicked() {
                        self.theme = if self.theme == "dark" {
                            self.status = "Light theme".to_string();
                            "light".to_string()
                        } else {
                            self.status = "Dark theme".to_string();
                            "dark".to_string()
                        };
                    }
                });
            });
        });

        egui::TopBottomPanel::bottom("status_bar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!(
                        "{} lines | {}",
                        self.buffer.len_lines(),
                        self.theme
                    ));
                });
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let text = self.buffer.text();
                ui.add(
                    egui::TextEdit::multiline(&mut text.as_str())
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                // TextEdit requires a mutable string, so we only display the
                // buffer here. Editing will be wired through Buffer::apply
                // once the editor widget is implemented.
            });
        });
    }
}

impl eframe::App for OcelotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            self.ui(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::HeadlessContext;

    #[test]
    fn headless_ui_does_not_panic() {
        let mut app = OcelotApp::new();
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
        assert_eq!(app.buffer.len_lines(), 3);
    }
}
