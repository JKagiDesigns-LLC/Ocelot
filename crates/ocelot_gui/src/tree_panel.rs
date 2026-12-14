//! Project tree sidebar panel and workspace interactions.

use std::path::PathBuf;

use eframe::egui;
use ocelot_core::{WorkspaceEntry, WorkspaceTree};

use crate::icons;

/// Render the project tree as a left sidebar panel.
pub struct TreePanel {
    pub tree: WorkspaceTree,
}

impl TreePanel {
    /// Create an empty tree panel.
    pub fn new() -> Self {
        Self {
            tree: WorkspaceTree::new(),
        }
    }

    /// Render the tree inside an existing UI region.
    pub fn show_inside(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let mut clicked = None;
        ui.heading("Project");
        ui.separator();
        let root = self.tree.root_entry_ref().clone();
        if let Some(path) = render_entry(ui, &root, &mut self.tree) {
            clicked = Some(path);
        }
        clicked
    }

    /// Open a folder picker and load it as the workspace root.
    pub fn open_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            if let Err(e) = self.tree.open(&path) {
                eprintln!("failed to open workspace {path:?}: {e}");
            }
        }
    }

    /// Load a workspace root directly (e.g. from command-line args).
    pub fn open(&mut self, path: impl AsRef<std::path::Path>) {
        if let Err(e) = self.tree.open(path) {
            eprintln!("failed to open workspace: {e}");
        }
    }
}

impl Default for TreePanel {
    fn default() -> Self {
        Self::new()
    }
}

fn render_entry(
    ui: &mut egui::Ui,
    entry: &WorkspaceEntry,
    tree: &mut WorkspaceTree,
) -> Option<PathBuf> {
    match entry {
        WorkspaceEntry::None => {
            ui.label("No folder opened");
            None
        }
        WorkspaceEntry::File { name, path } => {
            // The glyph comes from the Lucide font; the name stays in the label so hover text
            // and accessibility read the plain file name.
            let label = ui.selectable_label(false, format!("{} {name}", icons::for_path(path)));
            if label.clicked() {
                return Some(path.clone());
            }
            None
        }
        WorkspaceEntry::Directory {
            name,
            path,
            children,
            expanded,
        } => {
            let id = ui.make_persistent_id(path.display().to_string());
            let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                *expanded,
            );
            let is_open_now = state.is_open();
            let response = state
                .show_header(ui, |ui| {
                    // A directory that is open gets the open-folder glyph; the collapsing header
                    // itself draws the chevron, so none is added here.
                    let folder = if is_open_now {
                        icons::FOLDER_OPEN
                    } else {
                        icons::FOLDER
                    };
                    let label = ui.selectable_label(false, format!("{folder} {name}"));
                    if label.double_clicked() {
                        tree.root_entry().toggle();
                    }
                })
                .body(|ui| -> Option<PathBuf> {
                    let mut clicked: Option<PathBuf> = None;
                    for child in children {
                        if let Some(path) = render_entry(ui, child, tree) {
                            clicked = Some(path);
                        }
                    }
                    clicked
                });
            if let WorkspaceEntry::Directory { expanded, .. } = tree.root_entry() {
                *expanded = is_open_now;
            }
            response.2.map(|r| r.inner).unwrap_or(None)
        }
    }
}
