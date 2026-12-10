//! Shell abstraction around egui/eframe.
//!
//! This module keeps the rest of the codebase decoupled from the specific
//! rendering toolkit so the editor engine can be reused with other front ends.

use eframe::egui;

use crate::app::OcelotApp;

/// Top-level shell: owns an [`OcelotApp`] and implements [`eframe::App`].
pub struct Shell {
    app: OcelotApp,
}

impl Shell {
    /// Create a new shell around the given app state.
    pub fn new(app: OcelotApp) -> Self {
        Self { app }
    }

    /// Run the native event loop.
    pub fn run(self) -> Result<(), eframe::Error> {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 720.0])
                .with_min_inner_size([640.0, 480.0]),
            ..Default::default()
        };
        eframe::run_native(
            "Ocelot",
            options,
            Box::new(|cc| {
                Ok(Box::new({
                    let ctx = cc.egui_ctx.clone();
                    let mut app = self.app;
                    app.apply_theme(&ctx);
                    app
                }))
            }),
        )
    }
}

impl eframe::App for Shell {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            self.app.ui(ui);
        });
    }
}

/// A thin wrapper for tests that need an egui context without a real window.
pub struct HeadlessContext {
    pub ctx: egui::Context,
}

impl Default for HeadlessContext {
    fn default() -> Self {
        Self::new()
    }
}

impl HeadlessContext {
    /// Create a headless egui context for unit testing.
    pub fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
        }
    }

    /// Run one update pass of `app` with a dummy screen rectangle.
    pub fn run(&self, app: &mut OcelotApp) {
        let _ = self.ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.ui(ui);
            });
        });
    }
}
