//! Native GUI shell for Ocelot, built on egui/eframe.

pub mod ai_worker;
pub mod app;
pub mod shell;

pub use app::OcelotApp;
pub use shell::Shell;
