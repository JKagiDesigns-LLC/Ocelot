//! LSP client lifecycle: spawn a server, initialize, send notifications, shutdown.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::jsonrpc::{Request, Response};
use crate::transport::{self, TransportError};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncBufReadExt;

/// Errors returned by [`Client`].
#[derive(Debug)]
pub enum ClientError {
    /// Failed to spawn the server process.
    Spawn(std::io::Error),
    /// A required pipe (stdin/stdout/stderr) was not available.
    MissingStream(&'static str),
    /// Serialization of an LSP message failed.
    Serialize(serde_json::Error),
    /// Deserialization of a response failed.
    Json(serde_json::Error),
    /// A request was sent but the server has already shut down.
    Shutdown(&'static str),
    /// The server returned a JSON-RPC error.
    Server(String),
    /// A response did not contain a result.
    MissingResult(&'static str),
    /// Timed out waiting for the server.
    Timeout(&'static str),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(e) => write!(f, "failed to spawn server: {e}"),
            Self::MissingStream(s) => write!(f, "missing {s} pipe"),
            Self::Serialize(e) => write!(f, "serialize error: {e}"),
            Self::Json(e) => write!(f, "json error: {e}"),
            Self::Shutdown(s) => write!(f, "server shutdown: {s}"),
            Self::Server(s) => write!(f, "server error: {s}"),
            Self::MissingResult(s) => write!(f, "missing result for {s}"),
            Self::Timeout(s) => write!(f, "timeout waiting for {s}"),
        }
    }
}

impl std::error::Error for ClientError {}

/// Initialize request parameters (LSP `InitializeParams`).
///
/// Kept minimal for Phase 1; additional fields are added as needed.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    pub process_id: Option<u32>,
    pub root_uri: Option<String>,
    pub capabilities: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_info: Option<ClientInfo>,
}

impl InitializeParams {
    /// Build default params for the current process and a local root path.
    pub fn with_root(root_uri: String) -> Self {
        Self {
            process_id: Some(std::process::id()),
            root_uri: Some(root_uri),
            capabilities: serde_json::json!({}),
            client_info: Some(ClientInfo {
                name: "ocelot".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClientInfo {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Initialize response result (LSP `InitializeResult`).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    pub capabilities: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_info: Option<ServerInfo>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// A running language server connection.
///
/// Owns the child process and the two transport tasks that pump messages
/// between the server and the caller.
pub struct Client {
    server: tokio::process::Child,
    request_tx: tokio::sync::mpsc::UnboundedSender<Request>,
    response_rx: tokio::sync::mpsc::UnboundedReceiver<Response>,
    next_id: AtomicU64,
}

impl Client {
    /// Spawn a language server from a command and start the I/O pumps.
    pub async fn spawn(mut command: tokio::process::Command) -> Result<Self, ClientError> {
        let mut server = command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(ClientError::Spawn)?;

        let stdin = server
            .stdin
            .take()
            .ok_or(ClientError::MissingStream("stdin"))?;
        let stdout = server
            .stdout
            .take()
            .ok_or(ClientError::MissingStream("stdout"))?;
        let stderr = server
            .stderr
            .take()
            .ok_or(ClientError::MissingStream("stderr"))?;

        let (request_tx, mut request_rx) = tokio::sync::mpsc::unbounded_channel::<Request>();
        let (response_tx, response_rx) = tokio::sync::mpsc::unbounded_channel::<Response>();

        // Writer task: serialize outgoing requests/notifications.
        tokio::spawn(async move {
            let mut writer = tokio::io::BufWriter::new(stdin);
            while let Some(req) = request_rx.recv().await {
                if let Err(e) = transport::write_json(&mut writer, &req).await {
                    eprintln!("lsp client writer error: {e}");
                    break;
                }
            }
        });

        // Reader task: deserialize incoming responses.
        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stdout);
            loop {
                match transport::read_json::<_, Response>(&mut reader).await {
                    Ok(resp) => {
                        if response_tx.send(resp).is_err() {
                            break;
                        }
                    }
                    Err(TransportError::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                        // Server closed stdout; exit gracefully.
                        break;
                    }
                    Err(e) => {
                        eprintln!("lsp client reader error: {e}");
                        break;
                    }
                }
            }
        });

        // Stderr drain: prevents the pipe buffer from filling and blocking.
        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stderr);
            let mut line = String::new();
            while let Ok(n) = reader.read_line(&mut line).await {
                if n == 0 {
                    break;
                }
                eprint!("[lsp-server-stderr] {}", line);
                line.clear();
            }
        });

        Ok(Self {
            server,
            request_tx,
            response_rx,
            next_id: AtomicU64::new(1),
        })
    }

    /// Send the `initialize` request and wait for the response.
    pub async fn initialize(
        &mut self,
        params: InitializeParams,
    ) -> Result<InitializeResult, ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = Request::with_id(
            id,
            "initialize",
            serde_json::to_value(params).map_err(ClientError::Serialize)?,
        );
        self.request_tx
            .send(req)
            .map_err(|_| ClientError::Shutdown("request channel closed"))?;

        let resp = tokio::time::timeout(INIT_TIMEOUT, self.response_rx.recv())
            .await
            .map_err(|_| ClientError::Timeout("initialize"))?
            .ok_or(ClientError::Shutdown("response channel closed"))?;

        if let Some(err) = resp.error {
            return Err(ClientError::Server(err.message));
        }

        let result = resp
            .result
            .ok_or(ClientError::MissingResult("initialize"))?;
        serde_json::from_value(result).map_err(ClientError::Json)
    }

    /// Send the `shutdown` request and `exit` notification, then kill the server.
    pub async fn shutdown(mut self) -> Result<(), ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = Request::with_id(id, "shutdown", serde_json::json!(null));
        self.request_tx
            .send(req)
            .map_err(|_| ClientError::Shutdown("request channel closed"))?;

        let _resp = tokio::time::timeout(SHUTDOWN_TIMEOUT, self.response_rx.recv())
            .await
            .map_err(|_| ClientError::Timeout("shutdown"))?;

        let exit = Request::notification("exit", serde_json::json!(null));
        let _ = self.request_tx.send(exit);

        // Give the server a moment to exit cleanly before killing it.
        tokio::time::timeout(SHUTDOWN_TIMEOUT, self.server.wait())
            .await
            .ok();
        let _ = self.server.kill().await;
        Ok(())
    }

    /// Send a notification (no response expected).
    pub fn notify(
        &self,
        method: impl Into<String>,
        params: serde_json::Value,
    ) -> Result<(), ClientError> {
        let req = Request::notification(method, params);
        self.request_tx
            .send(req)
            .map_err(|_| ClientError::Shutdown("request channel closed"))
    }

    /// Send a request and return the raw JSON result (or error) asynchronously.
    pub async fn request(
        &mut self,
        method: impl Into<String>,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = Request::with_id(id, method, params);
        self.request_tx
            .send(req)
            .map_err(|_| ClientError::Shutdown("request channel closed"))?;

        let resp = tokio::time::timeout(REQUEST_TIMEOUT, self.response_rx.recv())
            .await
            .map_err(|_| ClientError::Timeout("request"))?
            .ok_or(ClientError::Shutdown("response channel closed"))?;

        if let Some(err) = resp.error {
            return Err(ClientError::Server(err.message));
        }
        resp.result.ok_or(ClientError::MissingResult("request"))
    }
}

const INIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const SHUTDOWN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initialize_params_serializes() {
        let params = InitializeParams::default();
        let v = serde_json::to_value(params).unwrap();
        assert!(v["processId"].is_null());
    }

    #[test]
    fn request_builds_valid_message() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        // We can't spawn a real server, but we can verify the request body shape.
        rt.block_on(async {
            // next_id starts at 1, request increments to 2 if a client existed, but no client here.
            let params = serde_json::json!({"textDocument": {"uri": "file:///tmp/test.rs"}, "position": {"line": 0, "character": 0}});
            let req = Request::with_id(1, "textDocument/hover", params.clone());
            assert_eq!(req.method, "textDocument/hover");
            assert_eq!(req.params, Some(params));
        });
    }

    #[test]
    fn initialize_params_with_root_uri_serializes() {
        let params = InitializeParams::with_root("file:///home/user/project".to_string());
        let v = serde_json::to_value(params).unwrap();
        assert_eq!(v["processId"], serde_json::json!(std::process::id()));
        assert_eq!(v["rootUri"], serde_json::json!("file:///home/user/project"));
    }
}
