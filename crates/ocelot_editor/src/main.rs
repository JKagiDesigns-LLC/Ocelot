//! Ocelot editor binary entry point.
//!
//! Accepts the same shape of arguments VS Code's `code` command does: a path argument
//! opens a folder as the workspace or a file in a tab, so the editor can be launched
//! straight into a project from a terminal or a file manager.

use ocelot_gui::{OcelotApp, Shell};

fn main() -> Result<(), eframe::Error> {
    let mut app = OcelotApp::default();
    for arg in std::env::args().skip(1) {
        // Flags are ignored rather than rejected: the argument shape is paths only, and
        // refusing to start over an unrecognised flag would be worse than ignoring it.
        if arg.starts_with('-') {
            continue;
        }
        if let Ok(path) = std::fs::canonicalize(&arg) {
            app.open_path(path);
        }
    }
    Shell::new(app).run()
}
