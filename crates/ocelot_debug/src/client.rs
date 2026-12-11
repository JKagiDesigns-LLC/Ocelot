//! DAP client lifecycle and message framing.

use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::process::{Child, Command};

/// Errors from the debug adapter client.
#[derive(Debug, thiserror::Error)]
pub enum DebugAdapterError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serde error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("process not running")]
    NotRunning,
    #[error("server error: {0}")]
    Server(String),
}

/// A very small DAP client that can launch a debug adapter and exchange messages.
pub struct DebugAdapterClient {
    child: Child,
    writer: BufWriter<tokio::process::ChildStdin>,
    reader: BufReader<tokio::process::ChildStdout>,
    next_seq: i64,
}

impl DebugAdapterClient {
    /// Launch a debug adapter binary and initialize stdin/stdout handles.
    pub async fn launch(
        adapter_path: impl AsRef<std::path::Path>,
    ) -> Result<Self, DebugAdapterError> {
        let mut child = Command::new(adapter_path.as_ref())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let stdin = child.stdin.take().ok_or(DebugAdapterError::NotRunning)?;
        let stdout = child.stdout.take().ok_or(DebugAdapterError::NotRunning)?;

        Ok(Self {
            child,
            writer: BufWriter::new(stdin),
            reader: BufReader::new(stdout),
            next_seq: 1,
        })
    }

    /// Send a DAP request with the given command and optional arguments.
    pub async fn request(
        &mut self,
        command: &str,
        arguments: Option<serde_json::Value>,
    ) -> Result<crate::message::DebugResponse, DebugAdapterError> {
        let seq = self.next_seq;
        self.next_seq += 1;
        let req = crate::message::DebugRequest {
            seq,
            command: command.to_string(),
            arguments,
        };
        let payload = serde_json::to_string(&req)?;
        let header = format!("Content-Length: {}\r\n\r\n{}", payload.len(), payload);
        self.writer.write_all(header.as_bytes()).await?;
        self.writer.flush().await?;

        let mut content_length = None;
        loop {
            let mut line = String::new();
            if self.reader.read_line(&mut line).await? == 0 {
                return Err(DebugAdapterError::NotRunning);
            }
            if line == "\r\n" {
                break;
            }
            if let Some(len) = line.strip_prefix("Content-Length: ") {
                content_length = Some(len.trim().parse::<usize>().map_err(|e| {
                    DebugAdapterError::Server(format!("invalid Content-Length: {e}"))
                })?);
            }
        }
        let len = content_length.ok_or_else(|| {
            DebugAdapterError::Server("missing Content-Length header".to_string())
        })?;
        let mut buf = vec![0u8; len];
        self.reader.read_exact(&mut buf).await?;
        let resp: crate::message::DebugResponse = serde_json::from_slice(&buf)?;
        Ok(resp)
    }

    /// Initialize the adapter.
    pub async fn initialize(&mut self) -> Result<crate::message::DebugResponse, DebugAdapterError> {
        let args = serde_json::json!({
            "adapterID": "ocelot",
            "linesStartAt1": true,
            "columnsStartAt1": true,
            "supportsVariableType": true,
        });
        self.request("initialize", Some(args)).await
    }

    /// Terminate the adapter process.
    pub async fn stop(mut self) -> Result<(), DebugAdapterError> {
        self.child.start_kill()?;
        let _ = self.child.wait().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn framing_header_format() {
        let payload = r#"{"seq":1,"type":"request","command":"initialize","arguments":{}}"#;
        let header = format!("Content-Length: {}\r\n\r\n{}", payload.len(), payload);
        assert!(header.contains("Content-Length: 64"));
    }

    #[test]
    fn parse_response_from_framed_bytes() {
        let payload =
            r#"{"seq":2,"request_seq":1,"type":"response","success":true,"command":"initialize"}"#;
        let framed = format!("Content-Length: {}\r\n\r\n{}", payload.len(), payload);
        // Simulate reading header + body from a buffer.
        let mut lines = framed.lines();
        let mut content_length = None;
        for line in lines.by_ref() {
            if line.is_empty() {
                break;
            }
            if let Some(len) = line.strip_prefix("Content-Length: ") {
                content_length = Some(len.parse::<usize>().unwrap());
            }
        }
        let len = content_length.unwrap();
        let body: String = lines.collect::<Vec<_>>().join("\n");
        let body = body.as_bytes();
        assert_eq!(body.len(), len);
        let resp: crate::message::DebugResponse = serde_json::from_slice(body).unwrap();
        assert_eq!(resp.command, "initialize");
        assert!(resp.success);
    }
}
