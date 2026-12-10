//! Ocelot editor binary entry point.

use ocelot_gui::{OcelotApp, Shell};

fn main() -> Result<(), eframe::Error> {
    let app = OcelotApp::new();
    Shell::new(app).run()
}
