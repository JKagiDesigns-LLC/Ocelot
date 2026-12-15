//! Native GUI shell for Ocelot, built on egui/eframe.

pub mod ai_worker;
pub mod app;
pub mod icons;
pub mod lsp_worker;
pub mod markdown;
pub mod pty_worker;
pub mod scm_panel;
pub mod search_worker;
pub mod shell;
pub mod telemetry;
pub mod terminal_panel;
pub mod tree_panel;
pub mod updater;

pub use app::OcelotApp;
pub use shell::Shell;
