//! Ocelot extension host.
//!
//! The extension host runs out-of-process from the GUI so a blocking or
//! crashing extension cannot freeze the editor.
//!
//! This crate contains:
//! - [`vscode_api`] — the `vscode.*` compatibility shim surface,
//! - [`sandbox`] — child-process isolation for extension code
//!   ([`sandbox::Sandbox`] raw pipes, [`sandbox::HostProcess`] JSON-RPC
//!   worker with a scrubbed environment),
//! - [`ocx`] — the first-party `.ocx` package manifest/importer,
//! - [`marketplace`] — registry client (search/install/update),
//! - [`ExtensionHost`] — manager for active extension sandboxes.

pub mod marketplace;
pub mod ocx;
pub mod sandbox;
pub mod vscode_api;

pub use marketplace::{MarketplaceError, Registry, RegistryManifest, SearchResult};
pub use ocx::{
    import, read_manifest, Contributes, ExtensionCommand, ExtensionKeybinding, ExtensionManifest,
    ExtensionTheme, OcxError, Provenance,
};
pub use sandbox::{HostProcess, Sandbox, SandboxError};
pub use vscode_api::{commands, languages, window, workspace, TextDocument};

use std::collections::HashMap;

/// Manages the lifecycle of installed extensions.
#[derive(Default)]
pub struct ExtensionHost {
    active_extensions: HashMap<String, Sandbox>,
}

impl ExtensionHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns an extension by its binary path.
    pub fn spawn_extension(
        &mut self,
        id: String,
        bin: String,
        args: Vec<String>,
    ) -> Result<(), sandbox::SandboxError> {
        let sandbox = Sandbox::spawn(bin, args)?;
        self.active_extensions.insert(id, sandbox);
        Ok(())
    }

    /// Stops and removes an extension.
    pub fn stop_extension(&mut self, id: &str) -> Result<(), sandbox::SandboxError> {
        if let Some(mut sandbox) = self.active_extensions.remove(id) {
            sandbox.stop()?;
        }
        Ok(())
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.active_extensions.contains_key(id)
    }

    /// Return IDs of currently active extensions.
    pub fn active_extension_ids(&self) -> Vec<String> {
        self.active_extensions.keys().cloned().collect()
    }
}
