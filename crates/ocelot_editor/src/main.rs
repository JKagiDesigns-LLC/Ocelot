//! Ocelot editor binary entry point.

use ocelot_gui::{OcelotApp, Shell};

fn main() -> Result<(), eframe::Error> {
    let app = OcelotApp::default();
    Shell::new(app).run()
}
