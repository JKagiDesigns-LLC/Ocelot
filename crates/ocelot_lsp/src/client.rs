//! LSP client lifecycle: spawn a server, initialize, send notifications, shutdown.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::jsonrpc::{ErrorObject, Message, Request, Response};
use crate::protocol::{Registration, RegistrationParams, ServerCapabilities};
use crate::transport::{self, TransportError};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::io::AsyncBufReadExt;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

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
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    pub process_id: Option<u32>,
    pub root_uri: Option<String>,
    pub capabilities: crate::protocol::ClientCapabilities,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_info: Option<ClientInfo>,
}

impl InitializeParams {
    pub fn with_root(root_uri: String) -> Self {
        Self {
            process_id: Some(std::process::id()),
            root_uri: Some(root_uri),
            capabilities: crate::protocol::ClientCapabilities::default(),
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

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    pub capabilities: crate::protocol::ServerCapabilities,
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
pub struct Client {
    server: tokio::process::Child,
    outgoing_tx: UnboundedSender<Message>,
    response_rx: UnboundedReceiver<Response>,
    registration_rx: UnboundedReceiver<Registration>,
    /// Server-initiated notifications (diagnostics, progress): a request
    /// without an id is the server telling us something, not asking.
    notification_rx: UnboundedReceiver<(String, Option<serde_json::Value>)>,
    /// Capabilities advertised in the `initialize` response.
    capabilities: ServerCapabilities,
    /// Capabilities the server registered dynamically since startup.
    registrations: Vec<Registration>,
    next_id: AtomicU64,
}

impl Client {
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

        let (outgoing_tx, mut outgoing_rx) = tokio::sync::mpsc::unbounded_channel::<Message>();
        let (response_tx, response_rx) = tokio::sync::mpsc::unbounded_channel::<Response>();
        let (registration_tx, registration_rx) =
            tokio::sync::mpsc::unbounded_channel::<Registration>();
        let (notification_tx, notification_rx) =
            tokio::sync::mpsc::unbounded_channel::<(String, Option<serde_json::Value>)>();
        let (reply_tx, mut reply_rx) = tokio::sync::mpsc::unbounded_channel::<Response>();

        tokio::spawn(async move {
            let mut writer = tokio::io::BufWriter::new(stdin);
            while let Some(msg) = outgoing_rx.recv().await {
                if let Err(e) = transport::write_json(&mut writer, &msg).await {
                    eprintln!("lsp client writer error: {e}");
                    break;
                }
            }
        });

        // Reply channel: responses we build for server-initiated requests
        // (e.g. client/registerCapability) take the same path as responses the
        // server sends us.
        let reply_outgoing_tx = outgoing_tx.clone();
        tokio::spawn(async move {
            while let Some(resp) = reply_rx.recv().await {
                if reply_outgoing_tx.send(Message::Response(resp)).is_err() {
                    break;
                }
            }
        });

        let notification_tx = notification_tx.clone();
        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stdout);
            loop {
                let msg = match transport::read_json::<_, Message>(&mut reader).await {
                    Ok(msg) => msg,
                    Err(TransportError::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                        break;
                    }
                    Err(e) => {
                        eprintln!("lsp client reader error: {e}");
                        break;
                    }
                };
                match msg {
                    Message::Response(resp) => {
                        if response_tx.send(resp).is_err() {
                            break;
                        }
                    }
                    Message::Request(req) => {
                        // No id means notification: forward it instead of
                        // error-replying, which is where publishDiagnostics
                        // used to die on the floor.
                        if req.id.is_none() {
                            if notification_tx.send((req.method, req.params)).is_err() {
                                break;
                            }
                            continue;
                        }
                        if handle_server_request(req, &registration_tx, &reply_tx).is_err() {
                            break;
                        }
                    }
                }
            }
        });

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
            outgoing_tx,
            response_rx,
            registration_rx,
            notification_rx,
            capabilities: ServerCapabilities::default(),
            registrations: Vec::new(),
            next_id: AtomicU64::new(1),
        })
    }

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
        self.outgoing_tx
            .send(Message::Request(req))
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
        let init: InitializeResult = serde_json::from_value(result).map_err(ClientError::Json)?;
        self.capabilities = init.capabilities.clone();
        Ok(init)
    }

    pub async fn shutdown(mut self) -> Result<(), ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = Request::with_id(id, "shutdown", serde_json::json!(null));
        self.outgoing_tx
            .send(Message::Request(req))
            .map_err(|_| ClientError::Shutdown("request channel closed"))?;

        let _resp = tokio::time::timeout(SHUTDOWN_TIMEOUT, self.response_rx.recv())
            .await
            .map_err(|_| ClientError::Timeout("shutdown"))?;

        let exit = Request::notification("exit", serde_json::json!(null));
        let _ = self.outgoing_tx.send(Message::Request(exit));

        tokio::time::timeout(SHUTDOWN_TIMEOUT, self.server.wait())
            .await
            .ok();
        let _ = self.server.kill().await;
        Ok(())
    }

    pub fn notify(
        &self,
        method: impl Into<String>,
        params: serde_json::Value,
    ) -> Result<(), ClientError> {
        let req = Request::notification(method, params);
        self.outgoing_tx
            .send(Message::Request(req))
            .map_err(|_| ClientError::Shutdown("request channel closed"))
    }

    pub async fn request(
        &mut self,
        method: impl Into<String>,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = Request::with_id(id, method, params);
        self.outgoing_tx
            .send(Message::Request(req))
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

    /// Move any dynamically registered capabilities from the reader task into
    /// this client's registration list. Call before [`Client::supports`].
    pub fn sync_registrations(&mut self) {
        while let Ok(reg) = self.registration_rx.try_recv() {
            if self.registrations.len() >= MAX_REGISTRATIONS {
                eprintln!("lsp: registration limit reached, ignoring {}", reg.method);
                continue;
            }
            self.registrations.push(reg);
        }
    }

    /// Whether `method` is available for `path`: either advertised in the
    /// `initialize` response or registered dynamically for this document.
    pub fn supports(&self, method: &str, path: &Path) -> bool {
        self.capabilities.supports(method)
            || crate::protocol::dynamic_support(&self.registrations, method, path)
    }

    /// Drain everything the server has told us since the last drain: one
    /// entry per notification, method name plus raw params.
    pub fn take_notifications(&mut self) -> Vec<(String, Option<serde_json::Value>)> {
        let mut out = Vec::new();
        while let Ok(n) = self.notification_rx.try_recv() {
            out.push(n);
        }
        out
    }
}

const INIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const SHUTDOWN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// Upper bound on dynamically registered capabilities kept per session.
const MAX_REGISTRATIONS: usize = 256;

/// Handle a request the server initiated (`client/registerCapability` and
/// friends): forward registrations to the client and always reply, so an
/// unknown server method yields a JSON-RPC error instead of a dead connection.
/// Returns `Err(())` only when the reply channel is closed.
fn handle_server_request(
    req: Request,
    registration_tx: &UnboundedSender<Registration>,
    reply_tx: &UnboundedSender<Response>,
) -> Result<(), ()> {
    let id = req.id.clone();
    let (result, error) = match (req.method.as_str(), req.params) {
        ("client/registerCapability", Some(params)) => {
            match serde_json::from_value::<RegistrationParams>(params) {
                Ok(parsed) => {
                    for reg in parsed.registrations {
                        if registration_tx.send(reg).is_err() {
                            return Err(());
                        }
                    }
                    (Some(serde_json::Value::Null), None)
                }
                Err(e) => (
                    None,
                    Some(ErrorObject {
                        code: -32602,
                        message: format!("invalid registration params: {e}"),
                        data: None,
                    }),
                ),
            }
        }
        ("client/unregisterCapability", _) | ("window/workDoneProgress/create", _) => {
            (Some(serde_json::Value::Null), None)
        }
        (other, _) => (
            None,
            Some(ErrorObject {
                code: -32601,
                message: format!("method not found: {other}"),
                data: None,
            }),
        ),
    };

    // No id means the server sent a notification: nothing to reply to.
    let Some(id) = id else {
        return Ok(());
    };
    let resp = Response {
        jsonrpc: "2.0".to_string(),
        id: Some(id),
        result,
        error,
    };
    reply_tx.send(resp).map_err(|_| ())
}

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
        rt.block_on(async {
            let params = serde_json::json!({
                "textDocument": {
                    "uri": "file:///tmp/test.rs",
                    "position": { "line": 0, "character": 0 }
                }
            });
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
