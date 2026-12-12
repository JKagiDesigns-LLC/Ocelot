//! DAP client lifecycle and message framing.

use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::process::{Child, Command};

/// A single raw DAP message read from the adapter (event or response).
#[derive(Clone, Debug)]
pub enum DebugMessage {
    Event(crate::message::DebugEvent),
    Response(crate::message::DebugResponse),
}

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

    /// Send a launch request with the given configuration.
    pub async fn launch_request(
        &mut self,
        config: &crate::message::LaunchConfig,
    ) -> Result<crate::message::DebugResponse, DebugAdapterError> {
        let args = serde_json::json!({
            "program": config.program,
            "args": config.args,
            "cwd": config.cwd,
        });
        self.request("launch", Some(args)).await
    }

    /// Send a setBreakpoints request for a single source.
    pub async fn set_breakpoints(
        &mut self,
        source: &str,
        lines: &[u32],
    ) -> Result<crate::message::DebugResponse, DebugAdapterError> {
        let breakpoints: Vec<serde_json::Value> = lines
            .iter()
            .map(|line| serde_json::json!({ "line": line }))
            .collect();
        let args = serde_json::json!({
            "source": { "path": source },
            "breakpoints": breakpoints,
            "lines": lines,
        });
        self.request("setBreakpoints", Some(args)).await
    }

    /// Send a configurationDone request to finish initialization.
    pub async fn configuration_done(
        &mut self,
    ) -> Result<crate::message::DebugResponse, DebugAdapterError> {
        self.request("configurationDone", None).await
    }

    /// Poll for the next event or response emitted by the adapter.
    ///
    /// This reads async from stdout and returns `None` when the adapter exits.
    pub async fn poll_message(&mut self) -> Result<Option<DebugMessage>, DebugAdapterError> {
        let mut content_length = None;
        loop {
            let mut line = String::new();
            let bytes_read = self.reader.read_line(&mut line).await?;
            if bytes_read == 0 {
                return Ok(None);
            }
            if line == "\r\n" || line == "\n" {
                if content_length.is_some() {
                    break;
                }
                continue;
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

        if buf.first().copied().unwrap_or(0) == b'{' {
            let value: serde_json::Value = serde_json::from_slice(&buf)?;
            if value.get("type").and_then(|t| t.as_str()) == Some("event") {
                let event: crate::message::DebugEvent = serde_json::from_slice(&buf)?;
                return Ok(Some(DebugMessage::Event(event)));
            }
        }
        let resp: crate::message::DebugResponse = serde_json::from_slice(&buf)?;
        Ok(Some(DebugMessage::Response(resp)))
    }

    /// Terminate the adapter process.
    pub async fn stop(mut self) -> Result<(), DebugAdapterError> {
        let _ = self.request("disconnect", None).await;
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

    #[test]
    fn launch_config_parses_json() {
        let text = r#"{
              "adapter_path": "/usr/bin/dummy-debugger",
              "program": "/tmp/a.out",
              "args": ["--verbose"],
              "cwd": "/tmp"
          }"#;
        let config = crate::message::LaunchConfig::from_json(text).unwrap();
        assert_eq!(config.adapter_path, "/usr/bin/dummy-debugger");
        assert_eq!(config.program, "/tmp/a.out");
        assert_eq!(config.args, vec!["--verbose".to_string()]);
        assert_eq!(config.cwd, Some("/tmp".to_string()));
    }
}
