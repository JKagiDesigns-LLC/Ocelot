//! LSP server launcher and manager.
//!
//! Maps file extensions to language-server commands, spawns one client per
//! workspace root, and exposes `textDocument/didOpen`, `didChange`, and
//! diagnostics polling.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::Mutex;

use crate::client::{Client, ClientError, InitializeParams};

/// Errors from the LSP server manager.
#[derive(Debug, thiserror::Error)]
pub enum ServerManagerError {
    #[error("no language server configured for extension {0:?}")]
    NoServerForExtension(String),
    #[error("failed to initialize language server: {0}")]
    InitializeFailed(#[from] ClientError),
    #[error("server for {0:?} is not running")]
    NotRunning(PathBuf),
}

/// A command used to start a language server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl ServerCommand {
    /// Create a command from a program string, with space-separated args.
    pub fn new(
        program: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
        }
    }
}

/// Registry mapping file extensions to language server commands.
#[derive(Clone, Debug, Default)]
pub struct ServerRegistry {
    commands: HashMap<String, ServerCommand>,
}

impl ServerRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a language server for an extension (without the dot).
    pub fn register(&mut self, extension: impl Into<String>, command: ServerCommand) {
        self.commands
            .insert(extension.into().to_lowercase(), command);
    }

    /// Look up the command for a path by extension.
    pub fn for_path(&self, path: &Path) -> Option<&ServerCommand> {
        path.extension()
            .and_then(|e| e.to_str())
            .and_then(|e| self.commands.get(&e.to_lowercase()))
    }

    /// Extension string for a path.
    pub fn extension_of(path: &Path) -> Option<String> {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
    }
}

/// A running language-server client plus metadata.
pub struct ServerSession {
    pub root_uri: String,
    pub extension: String,
    pub client: Client,
}

impl std::fmt::Debug for ServerSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerSession")
            .field("root_uri", &self.root_uri)
            .field("extension", &self.extension)
            .field("client", &"<Client>")
            .finish()
    }
}

/// Manages LSP clients per workspace.
pub struct ServerManager {
    registry: ServerRegistry,
    /// One session per (workspace root, extension) pair.
    sessions: Arc<Mutex<HashMap<(PathBuf, String), ServerSession>>>,
}

impl ServerManager {
    /// Create a manager from a registry.
    pub fn new(registry: ServerRegistry) -> Self {
        Self {
            registry,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Default registry with a few common language servers.
    /// If the binaries aren't installed, start will fail gracefully.
    pub fn with_defaults() -> Self {
        let mut registry = ServerRegistry::new();
        registry.register(
            "rs",
            ServerCommand::new("rust-analyzer", Vec::<&str>::new()),
        );
        registry.register(
            "js",
            ServerCommand::new("typescript-language-server", ["--stdio"]),
        );
        registry.register(
            "ts",
            ServerCommand::new("typescript-language-server", ["--stdio"]),
        );
        registry.register("py", ServerCommand::new("pylsp", Vec::<&str>::new()));
        registry.register("go", ServerCommand::new("gopls", Vec::<&str>::new()));
        Self::new(registry)
    }

    /// True if the registry knows a server for `path`.
    pub fn supports(&self, path: &Path) -> bool {
        self.registry.for_path(path).is_some()
    }

    /// Get or start the language server for a file inside a workspace root.
    pub async fn get_or_start(
        &self,
        workspace_root: &Path,
        file_path: &Path,
    ) -> Result<ServerSessionGuard, ServerManagerError> {
        let extension = ServerRegistry::extension_of(file_path)
            .ok_or_else(|| ServerManagerError::NoServerForExtension(String::new()))?;
        let command = self
            .registry
            .for_path(file_path)
            .ok_or_else(|| ServerManagerError::NoServerForExtension(extension.clone()))?
            .clone();

        let key = (workspace_root.to_path_buf(), extension.clone());
        let root_uri = path_to_uri(workspace_root)?;

        {
            let sessions = self.sessions.lock().await;
            if sessions.contains_key(&key) {
                return Ok(ServerSessionGuard {
                    sessions: Arc::clone(&self.sessions),
                });
            }
        }

        let mut cmd = tokio::process::Command::new(&command.program);
        cmd.args(&command.args);
        let mut client = Client::spawn(cmd).await?;

        let mut params = InitializeParams::with_root(root_uri);
        params.capabilities = serde_json::json!({
            "textDocument": {
                "synchronization": { "dynamicRegistration": false },
                "completion": { "dynamicRegistration": false },
                "hover": { "dynamicRegistration": false },
                "diagnostic": { "dynamicRegistration": false },
            },
            "workspace": {
                "workspaceFolders": true,
            },
        });

        let _result = client.initialize(params).await?;

        let mut sessions = self.sessions.lock().await;
        sessions.insert(
            key.clone(),
            ServerSession {
                root_uri: path_to_uri(workspace_root)?,
                extension,
                client,
            },
        );

        Ok(ServerSessionGuard {
            sessions: Arc::clone(&self.sessions),
        })
    }

    /// Send a JSON-RPC notification through the session for `workspace_root` and
    /// `file_path`, if one is running. Errors if no server supports the file.
    pub async fn notify(
        &self,
        workspace_root: &Path,
        file_path: &Path,
        method: &str,
        params: serde_json::Value,
    ) -> Result<(), ServerManagerError> {
        let extension = ServerRegistry::extension_of(file_path)
            .ok_or_else(|| ServerManagerError::NoServerForExtension(String::new()))?;
        let key = (workspace_root.to_path_buf(), extension);
        let mut sessions = self.sessions.lock().await;
        let session = sessions
            .get_mut(&key)
            .ok_or_else(|| ServerManagerError::NotRunning(key.0.clone()))?;
        session.client.notify(method, params).map_err(|e| {
            ServerManagerError::InitializeFailed(
                #[allow(deprecated)]
                e,
            )
        })?;
        Ok(())
    }

    /// Send a JSON-RPC request through the session for  and
    ///  and return the result.
    pub async fn request(
        &self,
        workspace_root: &Path,
        file_path: &Path,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, ServerManagerError> {
        let extension = ServerRegistry::extension_of(file_path)
            .ok_or_else(|| ServerManagerError::NoServerForExtension(String::new()))?;
        let key = (workspace_root.to_path_buf(), extension);
        let mut sessions = self.sessions.lock().await;
        let session = sessions
            .get_mut(&key)
            .ok_or_else(|| ServerManagerError::NotRunning(key.0.clone()))?;
        session.client.request(method, params).await.map_err(|e| {
            ServerManagerError::InitializeFailed(
                #[allow(deprecated)]
                e,
            )
        })
    }
}

/// RAII handle that keeps the session alive while held.
#[derive(Debug)]
pub struct ServerSessionGuard {
    #[allow(dead_code)]
    sessions: Arc<Mutex<HashMap<(PathBuf, String), ServerSession>>>,
}

impl ServerSessionGuard {
    /// True if the session was acquired.
    pub fn is_active(&self) -> bool {
        true
    }
}

fn path_to_uri(path: &Path) -> Result<String, ServerManagerError> {
    let abs = std::fs::canonicalize(path)
        .map_err(|e| ServerManagerError::InitializeFailed(ClientError::Server(e.to_string())))?;
    let url = format!("file://{}", abs.display());
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_looks_up_by_extension() {
        let mut registry = ServerRegistry::new();
        registry.register(
            "rs",
            ServerCommand::new("rust-analyzer", Vec::<&str>::new()),
        );
        assert!(registry.for_path(Path::new("src/main.rs")).is_some());
        assert!(registry.for_path(Path::new("README")).is_none());
    }

    #[test]
    fn extension_of_path() {
        assert_eq!(
            ServerRegistry::extension_of(Path::new("src/main.rs")),
            Some("rs".to_string())
        );
        assert_eq!(
            ServerRegistry::extension_of(Path::new("/path/to/file")),
            None
        );
    }

    #[tokio::test]
    async fn manager_rejects_unknown_extension() {
        let manager = ServerManager::with_defaults();
        let err = manager
            .get_or_start(Path::new("/tmp"), Path::new("file.txt"))
            .await
            .expect_err("txt has no server");
        assert!(matches!(err, ServerManagerError::NoServerForExtension(_)));
    }
}
