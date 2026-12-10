//! Native GUI shell for Ocelot, built on egui/eframe.

pub mod ai_worker;
pub mod app;
pub mod lsp_worker;
pub mod shell;
pub mod tree_panel;

pub use app::OcelotApp;
pub use shell::Shell;
