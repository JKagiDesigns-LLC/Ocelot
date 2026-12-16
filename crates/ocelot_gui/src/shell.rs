//! Shell abstraction around egui/eframe.
//!
//! This module keeps the rest of the codebase decoupled from the specific
//! rendering toolkit so the editor engine can be reused with other front ends.

use eframe::egui;

use crate::app::OcelotApp;

/// The Lucide icon font, vendored under `ocelot_gui/assets/fonts`.
const LUCIDE_FONT: &[u8] = include_bytes!("../assets/fonts/Lucide.ttf");

/// Register the bundled Lucide icon font with `ctx`.
///
/// The icon family is appended *after* egui's own fonts in every family the UI draws text
/// with. A glyph egui cannot find — Lucide lives in the private use area — then falls
/// through to Lucide, while ordinary text keeps rendering with egui's default font at its
/// existing size and style.
pub fn install_icon_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "lucide".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(LUCIDE_FONT)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        // `FontDefinitions::default()` defines both families, so neither lookup can fail.
        let list = fonts
            .families
            .get_mut(&family)
            .expect("egui's default FontDefinitions defines Proportional and Monospace");
        list.push("lucide".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Top-level shell: owns an [`OcelotApp`] and implements [`eframe::App`].
pub struct Shell {
    app: OcelotApp,
    /// Whether the window opens fullscreen: the demo recorder captures the
    /// whole screen, so the app under test should fill it.
    fullscreen: bool,
}

impl Shell {
    /// Create a new shell around the given app state.
    pub fn new(app: OcelotApp) -> Self {
        Self {
            app,
            fullscreen: false,
        }
    }

    /// Open the window fullscreen (used by the screen-recording demo mode).
    pub fn with_fullscreen(mut self, on: bool) -> Self {
        self.fullscreen = on;
        self
    }

    /// Run the native event loop.
    pub fn run(self) -> Result<(), eframe::Error> {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 720.0])
                .with_min_inner_size([640.0, 480.0]),
            ..Default::default()
        };
        let result = eframe::run_native(
            "Ocelot",
            options,
            Box::new(|cc| {
                Ok(Box::new({
                    let ctx = cc.egui_ctx.clone();
                    if self.fullscreen {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                    }
                    let mut app = self.app;
                    install_icon_font(&ctx);
                    app.apply_theme(&ctx);
                    app
                }))
            }),
        );
        // The event loop only ends when the viewport closes; the app never
        // asks for that itself, so a clean return here is worth a line on
        // stderr for diagnosing the intermittent early exits.
        if result.is_ok() {
            eprintln!("ocelot: event loop ended (viewport closed)");
        }
        result
    }
}

impl eframe::App for Shell {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // The keymap engine lives outside egui's event system: hand it every key event
        // first, so chords and VIM commands fire before the widgets claim the key.
        let events: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        for event in &events {
            self.app.handle_event(event);
        }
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

    /// Run one frame through the *same* event pipeline the real shells use: every event
    /// visits [`OcelotApp::handle_event`] first, then egui digests the identical events.
    ///
    /// `run` skips the `handle_event` pass, so nothing the keymap does to input — the
    /// text-event suppression in particular — was ever exercised by the green test suite.
    /// That gap is how "cannot type anywhere" reached a release.
    pub fn pump(&self, app: &mut OcelotApp, events: Vec<egui::Event>) -> egui::FullOutput {
        for event in &events {
            app.handle_event(event);
        }
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            focused: true,
            events,
            ..Default::default()
        };
        self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.ui(ui);
            });
        })
    }

    /// Run one update pass and hand the full egui output to `inspect`.
    ///
    /// Lets tests assert on what the UI actually painted (text, shapes) rather than only on
    /// the primitives it tessellated into, which carry geometry but no strings.
    pub fn run_with_output<F>(&self, app: &mut OcelotApp, width: f32, height: f32, inspect: F)
    where
        F: FnOnce(&egui::FullOutput, &egui::Context),
    {
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        let full_output = self.ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.ui(ui);
            });
        });
        inspect(&full_output, &self.ctx);
    }

    /// Tessellate the app UI into clipped primitives for deterministic testing.
    ///
    /// This avoids needing a GPU or window, while still exercising the full
    /// egui layout pipeline. The returned primitives can be hashed or inspected
    /// for expected widgets/text in screenshot-style E2E tests.
    pub fn tessellate(
        &self,
        app: &mut OcelotApp,
        width: f32,
        height: f32,
    ) -> Vec<egui::ClippedPrimitive> {
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        let full_output = self.ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.ui(ui);
            });
        });
        self.ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point)
    }
}
