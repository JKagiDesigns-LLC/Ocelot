//! Ocelot extension host (Phase 3 scaffold).
//!
//! The extension host runs out-of-process from the GUI so a blocking or
//! crashing extension cannot freeze the editor (see
//! `docs/planning/architecture-decision.md`). This crate will contain:
//!
//! - [`vscode_api`] — the `vscode.*` compatibility shim surface
//!   (commands, workspace, languages, windows, `TextDocument`),
//! - [`sandbox`] — child-process isolation for extension code,
//! - [`ocx`] — the first-party `.ocx` package manifest/importer
//!   ([`ocx::import`] reads a `.vsix` archive and returns a validated
//!   [`ocx::ExtensionManifest`]),
//! - [`marketplace`] — registry client ([`marketplace::Registry`] with
//!   `search` / `fetch_manifest` / `download` against a configurable base
//!   URL).

pub mod marketplace;
pub mod ocx;
pub mod sandbox;
pub mod vscode_api;
