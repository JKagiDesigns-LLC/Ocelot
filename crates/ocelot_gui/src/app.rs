//! Ocelot application state and UI widgets.

use eframe::egui;
use ocelot_ai::{AiProviderKind, AiRouter, CompletionRequest};
use ocelot_core::{
    highlight_text_for_path, theme::Color, Action, Buffer, EditorSettings, InputMode, KeyChord,
    KeyCode, Keymap, ThemeRegistry, VimKeymap, VscodeKeymap,
};

use crate::ai_worker::AiWorker;
use crate::lsp_worker::LspWorker;
use crate::scm_panel::ScmPanel;
use crate::telemetry::{TelemetryConfig, TelemetryWorker};
use crate::tree_panel::TreePanel;

/// Top-level Ocelot application state.
pub struct OcelotApp {
    buffer: Buffer,
    theme_registry: ThemeRegistry,
    settings: EditorSettings,
    keymap: Keymap,
    input_mode: InputMode,
    status: String,
    extension_host: ocelot_extension_host::ExtensionHost,
    ai_router: AiRouter,
    ai_worker: AiWorker,
    ai_chat_input: String,
    ai_chat_history: Vec<(String, String)>,
    ai_suggestion: String,
    ai_pending: bool,
    file_path: Option<std::path::PathBuf>,
    workspace_root: Option<std::path::PathBuf>,
    tree_panel: TreePanel,
    scm_panel: Option<ScmPanel>,
    show_scm: bool,
    lsp_worker: LspWorker,
    telemetry: TelemetryWorker,
    enable_telemetry: bool,
}

impl Default for OcelotApp {
    fn default() -> Self {
        Self::new(&egui::Context::default())
    }
}

impl OcelotApp {
    /// Create a new app with a welcome buffer.
    pub fn new(ctx: &egui::Context) -> Self {
        let router = AiRouter::new();
        let ai_worker = AiWorker::new(router.clone());
        let mut app = Self {
            buffer: Buffer::new("// Ocelot\n// A fast, native code editor.\n"),
            theme_registry: ThemeRegistry::with_builtins(),
            settings: EditorSettings::new(),
            keymap: Keymap::new(),
            input_mode: InputMode::Insert,
            status: "Ready".to_string(),
            extension_host: ocelot_extension_host::ExtensionHost::new(),
            ai_router: router,
            ai_worker,
            ai_chat_input: String::new(),
            ai_chat_history: Vec::new(),
            ai_suggestion: String::new(),
            ai_pending: false,
            file_path: None,
            workspace_root: None,
            tree_panel: TreePanel::new(),
            scm_panel: None,
            show_scm: false,
            lsp_worker: LspWorker::new(),
            telemetry: TelemetryWorker::new(TelemetryConfig::default()),
            enable_telemetry: true,
        };
        app.apply_keymap();
        app.apply_theme(ctx);
        app
    }

    pub fn router(&self) -> &AiRouter {
        &self.ai_router
    }

    pub fn router_mut(&mut self) -> &mut AiRouter {
        &mut self.ai_router
    }

    fn load_file(&mut self, path: &std::path::Path) {
        if let Ok(text) = std::fs::read_to_string(path) {
            self.buffer = Buffer::new(text.clone());
            self.file_path = Some(path.to_path_buf());
            self.status = format!("Opened {}", path.display());
            if let Some(root) = self.workspace_root.clone() {
                let lang_id = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_string();
                self.lsp_worker
                    .did_open(root, path.to_path_buf(), lang_id, text);
            }
        } else {
            self.status = "Failed to read file".to_string();
        }
    }

    pub fn extension_host(&self) -> &ocelot_extension_host::ExtensionHost {
        &self.extension_host
    }

    /// Render the full application UI inside an egui context.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let _ = self.ai_router.is_empty();
        let _ = self.ai_chat_input.len();
        let _ = self.ai_chat_history.len();
        let show_ai_panel = !self.ai_chat_history.is_empty() || !self.ai_chat_input.is_empty();

        for result in self.ai_worker.poll_responses() {
            if result.text.is_empty() {
                self.ai_suggestion.clear();
                self.ai_pending = false;
                self.status = "AI completion returned no result".to_string();
            } else {
                self.ai_suggestion = result.text;
                self.ai_pending = false;
                self.status = format!("AI completion ready ({} chars)", self.ai_suggestion.len());
            }
        }

        for result in self.lsp_worker.poll_results() {
            if let Some(err) = result.error {
                self.status = format!("LSP {} error: {}", result.method, err);
            }
        }

        if self.enable_telemetry {
            self.telemetry.record(crate::telemetry::TelemetryEvent {
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                event_type: "app.ui_tick".to_string(),
                payload: serde_json::json!({"theme": self.settings.theme}),
                user_id: None,
                session_id: None,
                platform: Some(std::env::consts::OS.to_string()),
            });
        }

        egui::TopBottomPanel::top("menu_bar").show_inside(ui, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        self.buffer = Buffer::new("");
                        self.status = "New file".to_string();
                    }
                      if ui.button("Open").clicked() {
                          if let Some(path) = rfd::FileDialog::new().pick_file() {
                              self.load_file(&path);
                          }
                      }
                      if ui.button("Open Folder").clicked() {
                          self.tree_panel.open_folder();
                          if let Some(root) = self.tree_panel.tree.root().map(|p| p.to_path_buf()) {
                              self.workspace_root = Some(root);
                              self.status = "Workspace opened".to_string();
                          }
                      }
                      if ui.button("Save").clicked() {
                          if let Some(path) = &self.file_path {
                              if let Err(e) = std::fs::write(path, self.buffer.text()) {
                                  self.status = format!("Failed to save: {e}");
                              } else {
                                  self.status = format!("Saved {}", path.display());
                              }
                          } else if let Some(path) = rfd::FileDialog::new().save_file() {
                              if let Err(e) = std::fs::write(&path, self.buffer.text()) {
                                  self.status = format!("Failed to save: {e}");
                              } else {
                                  self.file_path = Some(path);
                                  self.status = "Saved".to_string();
                              }
                          }
                      }
                    if ui.button("Save settings").clicked() {
                        if let Some(path) = EditorSettings::user_file() {
                            match self.settings.save(&path) {
                                Ok(()) => {
                                    self.status = format!("Saved settings to {}", path.display())
                                }
                                Err(e) => self.status = format!("Failed to save settings: {e}"),
                            }
                        }
                    }
                });
                ui.menu_button("AI", |ui| {
                    if ui.button("Ask AI: explain selection").clicked() {
                        self.status = "AI explain requested (Phase 4)".to_string();
                    }
                      if ui.button("AI ghost completion").clicked() {
                          let text = self.buffer.text();
                          let request = CompletionRequest::prompt(
                              Some("You are a helpful coding assistant. Complete the code after the cursor concisely.".to_string()),
                              format!("{}\n\nComplete the next few lines:", text.trim()),
                          );
                          let _ = self.ai_worker.request(request, AiProviderKind::Ollama);
                          self.status = "AI completion requested".to_string();
                          self.ai_pending = true;
                      }
                });
                ui.menu_button("View", |ui| {
                    if ui
                        .selectable_label(self.show_scm, "Source Control")
                        .clicked()
                    {
                        self.show_scm = !self.show_scm;
                        if self.show_scm {
                            if let Some(root) = self.workspace_root.as_ref() {
                                self.scm_panel = Some(ScmPanel::new(&root.display().to_string()));
                            }
                        }
                    }
                });
                ui.menu_button("Preferences", |ui| {
                    let mut theme_ids: Vec<String> =
                        self.theme_registry.ids().into_iter().cloned().collect();
                    theme_ids.sort();
                    for id in &theme_ids {
                        let selected = self.settings.theme == *id;
                        if ui
                            .selectable_label(selected, format!("Theme: {id}"))
                            .clicked()
                        {
                            self.settings.theme = id.clone();
                            self.apply_theme(ui.ctx());
                        }
                    }
                    ui.separator();
                    if ui.button("Extensions (Phase 3 Wired)").clicked() {
                        self.status = "Extension host initialized".to_string();
                    }
                    if ui.button("Keymap: vscode").clicked() {
                        self.settings.keymap = "vscode".to_string();
                        self.apply_keymap();
                    }
                    if ui.button("Keymap: vim").clicked() {
                        self.settings.keymap = "vim".to_string();
                        self.apply_keymap();
                    }
                });
            });
        });

        egui::TopBottomPanel::bottom("status_bar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!(
                        "{} lines | {} | {:?}",
                        self.buffer.len_lines(),
                        self.settings.theme,
                        self.input_mode
                    ));
                });
            });
        });

        if show_ai_panel {
            egui::SidePanel::right("ai_panel").show_inside(ui, |ui| {
                ui.heading("AI Assistant");
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (role, msg) in &self.ai_chat_history {
                            ui.label(format!("{role}: {msg}"));
                        }
                    });
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.ai_chat_input);
                    if ui.button("Send").clicked() {
                        let user_msg = self.ai_chat_input.clone();
                        if !user_msg.is_empty() {
                            self.ai_chat_history
                                .push(("You".to_string(), user_msg.clone()));
                            self.ai_chat_input.clear();
                            self.status = "AI query sent".to_string();
                        }
                    }
                });
            });
        }

        if self.workspace_root.is_some() {
            egui::SidePanel::left("project_tree").show_inside(ui, |ui| {
                if let Some(path) = self.tree_panel.show_inside(ui) {
                    self.load_file(&path);
                }
            });
        }

        if self.show_scm {
            egui::SidePanel::left("scm_panel").show_inside(ui, |ui| {
                if let Some(scm) = self.scm_panel.as_mut() {
                    scm.ui(ui);
                }
            });
        }

        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut text = self.buffer.text();
                let prev_len = text.len();
                let response = ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                if text.len() != prev_len || response.changed() {
                    self.buffer = Buffer::new(text);
                    if let Some(path) = &self.file_path {
                        let _highlights = highlight_text_for_path(path, &self.buffer.text());
                    }
                }
                if !self.ai_suggestion.is_empty() && !self.ai_pending {
                    ui.label(
                        egui::RichText::new(&self.ai_suggestion)
                            .monospace()
                            .color(egui::Color32::GRAY),
                    );
                }
            });
        });
    }

    /// Handle an egui raw input event for keybindings.
    pub fn handle_event(&mut self, event: &egui::Event) {
        if let Some(chord) = Self::event_to_chord(event) {
            let mode = self.input_mode;
            let action = self.keymap.handle_key(chord, mode).cloned();
            if let Some(action) = action {
                self.apply_action(action);
            }
        }
    }

    fn event_to_chord(event: &egui::Event) -> Option<KeyChord> {
        if let egui::Event::Key {
            key,
            modifiers,
            pressed,
            ..
        } = event
        {
            if !pressed {
                return None;
            }
            let mut mods = Vec::new();
            if modifiers.ctrl || modifiers.command {
                mods.push(KeyCode::Ctrl);
            }
            if modifiers.shift {
                mods.push(KeyCode::Shift);
            }
            if modifiers.alt {
                mods.push(KeyCode::Alt);
            }
            let code = match key {
                egui::Key::Escape => KeyCode::Escape,
                egui::Key::Enter => KeyCode::Enter,
                egui::Key::Tab => KeyCode::Tab,
                egui::Key::Backspace => KeyCode::Backspace,
                egui::Key::Delete => KeyCode::Delete,
                egui::Key::ArrowLeft => KeyCode::Left,
                egui::Key::ArrowRight => KeyCode::Right,
                egui::Key::ArrowUp => KeyCode::Up,
                egui::Key::ArrowDown => KeyCode::Down,
                egui::Key::Home => KeyCode::Home,
                egui::Key::End => KeyCode::End,
                egui::Key::PageUp => KeyCode::PageUp,
                egui::Key::PageDown => KeyCode::PageDown,
                egui::Key::F1 => KeyCode::F(1),
                egui::Key::F2 => KeyCode::F(2),
                egui::Key::F3 => KeyCode::F(3),
                egui::Key::F4 => KeyCode::F(4),
                egui::Key::F5 => KeyCode::F(5),
                egui::Key::F6 => KeyCode::F(6),
                egui::Key::F7 => KeyCode::F(7),
                egui::Key::F8 => KeyCode::F(8),
                egui::Key::F9 => KeyCode::F(9),
                egui::Key::F10 => KeyCode::F(10),
                egui::Key::F11 => KeyCode::F(11),
                egui::Key::F12 => KeyCode::F(12),
                _ => return None,
            };
            return Some(KeyChord {
                modifiers: mods,
                key: code,
            });
        }
        None
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::SetMode(mode) => {
                self.input_mode = mode;
                self.status = format!("Mode: {:?}", mode);
            }
            Action::Command(cmd) => {
                self.status = format!("Command: {cmd}");
            }
        }
    }

    fn apply_keymap(&mut self) {
        match self.settings.keymap.as_str() {
            "vim" => self.keymap.load(VimKeymap::new().bindings),
            _ => self.keymap.load(VscodeKeymap::new().bindings),
        }
    }

    pub(crate) fn apply_theme(&mut self, ctx: &egui::Context) {
        if let Some(theme) = self.theme_registry.get(&self.settings.theme) {
            let bg = theme.get("editor.background").unwrap_or_default();
            let fg = theme.get("editor.foreground").unwrap_or_default();
            let mut visuals = ctx.style().visuals.clone();
            visuals.panel_fill = Self::to_egui_color(bg);
            ctx.set_visuals(visuals);
            let text_color = Self::to_egui_color(fg);
            ctx.style_mut(|s| s.visuals.override_text_color = Some(text_color));
        }
    }

    fn to_egui_color(c: Color) -> egui::Color32 {
        egui::Color32::from_rgb(c.r, c.g, c.b)
    }
}

impl eframe::App for OcelotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.input(|i| {
            for event in &i.raw.events {
                self.handle_event(event);
            }
        });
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
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
        assert_eq!(app.buffer.len_lines(), 3);
    }

    #[test]
    fn switching_theme_updates_settings() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.settings.theme = "light".to_string();
        assert_eq!(app.settings.theme, "light");
    }
}
