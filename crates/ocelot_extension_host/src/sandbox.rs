//! Sandboxed child-process extension host.
//!
//! Two layers:
//!
//! - [`Sandbox`] — the raw piped-process handle (`spawn`/`send`/`stop`),
//!   used by [`crate::ExtensionHost`] for cheap lifecycle management.
//! - [`HostProcess`] — the isolated extension worker: a child process
//!   speaking newline-delimited JSON-RPC 2.0 over stdin/stdout (mirroring
//!   the LSP transport's framing style), with a scrubbed environment and a
//!   bounded `start` / `request` / `stop` lifecycle.
//!
//! Everything is plain `std::process` — no async runtime, and no
//! platform-specific sandboxing (seccomp/landlock) without a `cfg` guard.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

use crate::ocx::ExtensionManifest;

/// Largest single JSON-RPC frame accepted on either direction (1 MiB).
/// Frames are read in bounded chunks, so a forged worker cannot grow the
/// host's memory without limit.
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

/// Upper bound on messages a single [`HostProcess::request`] will read
/// before giving up (notifications and stale replies count against it).
const MAX_REQUEST_READS: usize = 64;

/// Environment variables granted to extension workers. Everything else in
/// the host's environment is scrubbed via `Command::env_clear`.
pub const ENV_ALLOWLIST: &[&str] = &["PATH", "HOME", "LANG", "LC_ALL", "TMPDIR"];

/// Set on the worker so it can identify which extension it is running as.
pub const EXTENSION_ID_ENV: &str = "OCELOT_EXTENSION_ID";

/// Errors that can occur when managing a sandboxed process.
#[derive(Debug)]
pub enum SandboxError {
    /// Failed to launch the process.
    Spawn(io::Error),
    /// I/O error during communication.
    Io(io::Error),
    /// The process exited unexpectedly (code, or -1 if signalled).
    Exited(i32),
    /// `start` was called while a worker is already running.
    AlreadyRunning,
    /// An operation was attempted before `start` (or after `stop`).
    NotRunning,
    /// A frame was oversized or was not valid JSON-RPC.
    Protocol(String),
    /// The worker returned a JSON-RPC `error` object.
    Remote(String),
}

impl std::fmt::Display for SandboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SandboxError::Spawn(e) => write!(f, "failed to spawn process: {e}"),
            SandboxError::Io(e) => write!(f, "I/O error: {e}"),
            SandboxError::Exited(code) => write!(f, "process exited with code {code}"),
            SandboxError::AlreadyRunning => write!(f, "worker is already running"),
            SandboxError::NotRunning => write!(f, "worker is not running"),
            SandboxError::Protocol(msg) => write!(f, "protocol error: {msg}"),
            SandboxError::Remote(msg) => write!(f, "worker error: {msg}"),
        }
    }
}

impl std::error::Error for SandboxError {}

impl From<io::Error> for SandboxError {
    fn from(e: io::Error) -> Self {
        SandboxError::Io(e)
    }
}

/// A handle to a sandboxed child process.
pub struct Sandbox {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
}

impl Sandbox {
    /// Spawns a new child process with piped standard I/O.
    pub fn spawn<P, I>(bin: P, args: I) -> Result<Self, SandboxError>
    where
        P: AsRef<std::ffi::OsStr>,
        I: IntoIterator,
        I::Item: AsRef<std::ffi::OsStr>,
    {
        let mut command = Command::new(bin);
        command.args(args);
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());

        let mut child = command.spawn().map_err(SandboxError::Spawn)?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| SandboxError::Io(io::Error::other("failed to capture stdin")))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| SandboxError::Io(io::Error::other("failed to capture stdout")))?;

        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    /// Sends data to the child process's stdin.
    pub fn send(&mut self, data: &[u8]) -> Result<(), SandboxError> {
        self.stdin.write_all(data)?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Reads available data from the child process's stdout.
    /// Note: This is a blocking read.
    pub fn read_stdout(&mut self, buf: &mut [u8]) -> Result<usize, SandboxError> {
        Ok(self.stdout.read(buf)?)
    }

    /// Stops the child process immediately.
    pub fn stop(&mut self) -> Result<(), SandboxError> {
        self.child.kill().map_err(SandboxError::Io)
    }

    /// Waits for the child process to exit.
    pub fn wait(&mut self) -> Result<i32, SandboxError> {
        let status = self.child.wait().map_err(SandboxError::Io)?;
        status.code().ok_or(SandboxError::Exited(-1))
    }
}

/// A JSON-RPC extension worker: a child process with a scrubbed
/// environment and newline-delimited JSON-RPC 2.0 framing on stdin/stdout.
///
/// Lifecycle: [`start`](Self::start) spawns the worker with the extension's
/// manifest, [`request`](Self::request) exchanges one JSON-RPC
/// request/response pair (bounded), [`stop`](Self::stop) tears it down.
pub struct HostProcess {
    program: std::ffi::OsString,
    args: Vec<std::ffi::OsString>,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
    next_id: u64,
    extension_id: Option<String>,
}

impl HostProcess {
    /// Creates a handle for a worker binary; nothing is spawned until
    /// [`start`](Self::start).
    pub fn new<P, I>(program: P, args: I) -> Self
    where
        P: AsRef<std::ffi::OsStr>,
        I: IntoIterator,
        I::Item: AsRef<std::ffi::OsStr>,
    {
        Self {
            program: program.as_ref().to_os_string(),
            args: args
                .into_iter()
                .map(|a| a.as_ref().to_os_string())
                .collect(),
            child: None,
            stdin: None,
            stdout: None,
            next_id: 0,
            extension_id: None,
        }
    }

    /// Spawns the worker for `manifest`: minimal environment allowlist
    /// only, `OCELOT_EXTENSION_ID` set to the manifest id, piped stdin /
    /// stdout, stderr discarded (a pipe nobody drains can deadlock).
    pub fn start(&mut self, manifest: &ExtensionManifest) -> Result<(), SandboxError> {
        if self.child.is_some() {
            return Err(SandboxError::AlreadyRunning);
        }

        let mut command = Command::new(&self.program);
        command.args(&self.args);
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped());
        command.stderr(Stdio::null());

        command.env_clear();
        for key in ENV_ALLOWLIST {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command.env(EXTENSION_ID_ENV, &manifest.id);

        let mut child = command.spawn().map_err(SandboxError::Spawn)?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| SandboxError::Io(io::Error::other("failed to capture stdin")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| SandboxError::Io(io::Error::other("failed to capture stdout")))?;

        self.child = Some(child);
        self.stdin = Some(stdin);
        self.stdout = Some(BufReader::new(stdout));
        self.next_id = 0;
        self.extension_id = Some(manifest.id.clone());
        Ok(())
    }

    /// Sends one JSON-RPC request and waits for its response. Notifications
    /// and unrelated messages are skipped; at most [`MAX_REQUEST_READS`]
    /// messages are read before giving up.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, SandboxError> {
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.write_message(&message)?;

        for _ in 0..MAX_REQUEST_READS {
            let reply = self.read_message()?;
            if reply.get("id").and_then(Value::as_u64) != Some(id) {
                continue; // notification or unrelated message
            }
            if let Some(error) = reply.get("error") {
                return Err(SandboxError::Remote(error.to_string()));
            }
            return reply
                .get("result")
                .cloned()
                .ok_or_else(|| SandboxError::Protocol(format!("response {id} has no result")));
        }
        Err(SandboxError::Protocol(format!(
            "no response to request {id} within {MAX_REQUEST_READS} messages"
        )))
    }

    /// True between a successful `start` and `stop` (the child may already
    /// have exited on its own; the next I/O detects that).
    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }

    /// The id of the extension this worker was started for, if started.
    pub fn extension_id(&self) -> Option<&str> {
        self.extension_id.as_deref()
    }

    /// Tears the worker down: closes the pipes, then kills and reaps the
    /// child if it has not already exited. Returns the exit code (or -1 if
    /// the process was signalled).
    pub fn stop(&mut self) -> Result<i32, SandboxError> {
        let Some(mut child) = self.child.take() else {
            return Err(SandboxError::NotRunning);
        };
        self.stdin.take();
        self.stdout.take();

        let status = match child.try_wait().map_err(SandboxError::Io)? {
            Some(status) => status,
            None => {
                child.kill().map_err(SandboxError::Io)?;
                child.wait().map_err(SandboxError::Io)?
            }
        };
        Ok(status.code().unwrap_or(-1))
    }

    /// Writes one newline-delimited JSON frame to the worker's stdin.
    pub fn write_message(&mut self, value: &Value) -> Result<(), SandboxError> {
        let mut frame = serde_json::to_vec(value)
            .map_err(|e| SandboxError::Protocol(format!("could not encode frame: {e}")))?;
        frame.push(b'\n');
        if frame.len() > MAX_MESSAGE_BYTES {
            return Err(SandboxError::Protocol(format!(
                "outbound frame exceeds {MAX_MESSAGE_BYTES} bytes"
            )));
        }
        let stdin = self.stdin.as_mut().ok_or(SandboxError::NotRunning)?;
        stdin.write_all(&frame).map_err(SandboxError::Io)?;
        stdin.flush().map_err(SandboxError::Io)
    }

    /// Reads one raw newline-delimited frame from the worker's stdout,
    /// without the trailing newline. Bounded by [`MAX_MESSAGE_BYTES`].
    pub fn read_raw(&mut self) -> Result<Vec<u8>, SandboxError> {
        let stdout = self.stdout.as_mut().ok_or(SandboxError::NotRunning)?;
        let child = self.child.as_mut().ok_or(SandboxError::NotRunning)?;
        Self::read_frame(stdout, child)
    }

    fn read_message(&mut self) -> Result<Value, SandboxError> {
        let frame = self.read_raw()?;
        let text = std::str::from_utf8(&frame)
            .map_err(|e| SandboxError::Protocol(format!("frame is not UTF-8: {e}")))?;
        serde_json::from_str(text)
            .map_err(|e| SandboxError::Protocol(format!("frame is not valid JSON: {e}")))
    }

    /// Reads one frame via `fill_buf`/`consume`, never buffering more than
    /// [`MAX_MESSAGE_BYTES`] + one fill-buf chunk. Maps child EOF to
    /// `Exited` when the exit status is available.
    fn read_frame(
        stdout: &mut BufReader<ChildStdout>,
        child: &mut Child,
    ) -> Result<Vec<u8>, SandboxError> {
        let mut buf: Vec<u8> = Vec::new();
        loop {
            let consumed = {
                let available = stdout.fill_buf().map_err(SandboxError::Io)?;
                if available.is_empty() {
                    return Self::eof_error(child);
                }
                let take = match available.iter().position(|&b| b == b'\n') {
                    Some(pos) => {
                        buf.extend_from_slice(&available[..=pos]);
                        pos + 1
                    }
                    None => {
                        buf.extend_from_slice(available);
                        available.len()
                    }
                };
                if buf.len() > MAX_MESSAGE_BYTES {
                    return Err(SandboxError::Protocol(format!(
                        "inbound frame exceeds {MAX_MESSAGE_BYTES} bytes"
                    )));
                }
                take
            };
            stdout.consume(consumed);
            if buf.last() == Some(&b'\n') {
                buf.pop();
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
                return Ok(buf);
            }
        }
    }

    fn eof_error(child: &mut Child) -> Result<Vec<u8>, SandboxError> {
        match child.try_wait() {
            Ok(Some(status)) => Err(SandboxError::Exited(status.code().unwrap_or(-1))),
            Ok(None) => Err(SandboxError::Io(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "worker closed stdout",
            ))),
            Err(e) => Err(SandboxError::Io(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocx::Provenance;

    fn manifest(id: &str) -> ExtensionManifest {
        ExtensionManifest {
            id: id.to_string(),
            name: "Test Extension".to_string(),
            version: "1.0.0".to_string(),
            provenance: Provenance {
                source: "local".to_string(),
                imported_at: "2026-01-01T00:00:00Z".to_string(),
            },
            activation_events: Vec::new(),
            contributes: None,
        }
    }

    fn host(program: &str, args: &[&str]) -> HostProcess {
        HostProcess::new(program, args.iter().copied())
    }

    /// Return a long-running dummy process for tests on any platform.
    #[cfg(test)]
    fn dummy_long_running() -> (&'static str, Vec<String>) {
        #[cfg(windows)]
        return (
            "powershell",
            vec![
                "-Command".to_string(),
                "Start-Sleep -Seconds 10".to_string(),
            ],
        );
        #[cfg(not(windows))]
        return ("sleep", vec!["10".to_string()]);
    }

    /// Return a simple echo process for tests on any platform.
    #[cfg(test)]
    fn dummy_echo() -> (&'static str, Vec<String>) {
        #[cfg(windows)]
        return (
            "powershell",
            vec!["-Command".to_string(), "$input".to_string()],
        );
        #[cfg(not(windows))]
        return ("cat", vec![]);
    }

    /// Return a process that exits immediately with code 0.
    #[cfg(test)]
    fn dummy_noop() -> (&'static str, Vec<String>) {
        #[cfg(windows)]
        return ("cmd", vec!["/C".to_string(), "exit 0".to_string()]);
        #[cfg(not(windows))]
        return ("true", vec![]);
    }

    #[test]
    fn test_spawn_and_stop() {
        let (bin, args) = dummy_long_running();
        let mut sandbox = Sandbox::spawn(bin, args).expect("should spawn dummy process");

        assert!(sandbox.stop().is_ok());
    }

    #[test]
    fn test_pipe_communication() {
        let (bin, args) = dummy_echo();
        let mut sandbox = Sandbox::spawn(bin, args).expect("should spawn dummy echo");

        let msg = b"hello ocelot
";
        sandbox.send(msg).expect("should send");

        let mut buf = vec![0u8; msg.len()];
        sandbox.read_stdout(&mut buf).expect("should read");

        assert_eq!(&buf, msg);
        sandbox.stop().ok();
    }

    #[test]
    fn test_process_exit() {
        let (bin, args) = dummy_noop();
        let mut sandbox = Sandbox::spawn(bin, args).expect("should spawn dummy noop");

        let code = sandbox.wait().expect("should wait");
        assert_eq!(code, 0);
    }

    #[test]
    fn start_spawns_worker_and_stop_shuts_it_down() {
        let mut proc = host("sleep", &["10"]);
        assert!(!proc.is_running());

        proc.start(&manifest("com.example.sleep")).expect("start");
        assert!(proc.is_running());
        assert_eq!(proc.extension_id(), Some("com.example.sleep"));

        // Second start while running is rejected.
        let err = proc
            .start(&manifest("com.example.sleep"))
            .expect_err("double start");
        assert!(matches!(err, SandboxError::AlreadyRunning), "{err}");

        // Shutdown: 'sleep 10' is alive, so stop kills and reaps it.
        proc.stop().expect("stop");
        assert!(!proc.is_running());
    }

    #[test]
    fn lifecycle_ops_before_start_fail() {
        let mut proc = host("cat", &[] as &[&str]);
        let err = proc
            .request("ping", json!(null))
            .expect_err("request before start");
        assert!(matches!(err, SandboxError::NotRunning), "{err}");

        let err = proc.stop().expect_err("stop before start");
        assert!(matches!(err, SandboxError::NotRunning), "{err}");
    }

    #[test]
    fn framing_roundtrip_over_pipes() {
        // 'cat' echoes bytes back verbatim: one JSON frame out, same frame in.
        let mut proc = host("cat", &[] as &[&str]);
        proc.start(&manifest("com.example.echo")).expect("start");

        let message = json!({"jsonrpc": "2.0", "id": 1, "method": "echo", "params": {"x": 1}});
        proc.write_message(&message).expect("write frame");

        let frame = proc.read_raw().expect("read frame");
        let expected = serde_json::to_vec(&message).expect("serialize");
        assert_eq!(frame, expected);
        let parsed: Value = serde_json::from_slice(&frame).expect("frame is JSON");
        assert_eq!(parsed, message);

        proc.stop().expect("stop");
    }

    #[test]
    fn request_returns_worker_result() {
        // The worker replies to the first request (id starts at 1) then exits.
        let reply = r#"{"jsonrpc":"2.0","id":1,"result":"pong"}"#;
        let script = format!("read line; printf '%s\\n' '{reply}'");
        let mut proc = host("sh", &["-c", &script]);

        proc.start(&manifest("com.example.pong")).expect("start");
        let result = proc
            .request("ocelot/ping", json!({"ping": true}))
            .expect("request");
        assert_eq!(result, json!("pong"));

        // Worker exits after replying; stop must still succeed (reaps it).
        proc.stop().expect("stop after worker exit");
        assert!(!proc.is_running());
    }

    #[test]
    fn request_gives_up_after_bounded_reads() {
        // Worker floods notifications and never answers: request must stop
        // after MAX_REQUEST_READS messages instead of blocking forever.
        let script = r#"while :; do echo '{"jsonrpc":"2.0","method":"tick"}'; done"#;
        let mut proc = host("sh", &["-c", script]);

        proc.start(&manifest("com.example.flood")).expect("start");
        let err = proc
            .request("ocelot/ping", json!(null))
            .expect_err("no reply");
        assert!(matches!(err, SandboxError::Protocol(_)), "{err}");
        assert!(err.to_string().contains("no response"), "{err}");

        proc.stop().expect("stop");
    }

    #[test]
    fn environment_is_scrubbed_to_allowlist() {
        let mut proc = host("env", &[] as &[&str]);
        proc.start(&manifest("com.example.env")).expect("start");

        let mut out = Vec::new();
        for _ in 0..MAX_REQUEST_READS {
            match proc.read_raw() {
                Ok(frame) => {
                    out.extend_from_slice(&frame);
                    out.push(b'\n');
                }
                Err(e) => {
                    let done = matches!(e, SandboxError::Exited(_))
                        || matches!(&e, SandboxError::Io(io)
                            if io.kind() == io::ErrorKind::UnexpectedEof);
                    assert!(done, "unexpected read error: {e}");
                    break;
                }
            }
        }
        proc.stop().expect("stop");

        let text = String::from_utf8(out).expect("env output is UTF-8");
        let mut keys: Vec<&str> = text
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| line.split('=').next().unwrap_or(""))
            .collect();
        keys.sort_unstable();
        keys.dedup();

        assert!(keys.contains(&"PATH"), "PATH must be inherited: {keys:?}");
        assert!(
            keys.contains(&EXTENSION_ID_ENV),
            "extension id must be passed: {keys:?}"
        );
        let allowed: Vec<&str> = ENV_ALLOWLIST
            .iter()
            .copied()
            .chain([EXTENSION_ID_ENV])
            .collect();
        for key in &keys {
            assert!(allowed.contains(key), "environment leaked `{key}`");
        }
    }

    #[test]
    fn oversized_outbound_frame_is_rejected() {
        let mut proc = host("cat", &[] as &[&str]);
        proc.start(&manifest("com.example.big")).expect("start");

        let huge = Value::String("x".repeat(MAX_MESSAGE_BYTES + 1));
        let err = proc.write_message(&huge).expect_err("oversized frame");
        assert!(matches!(err, SandboxError::Protocol(_)), "{err}");

        // The worker is still usable after the rejection.
        let message = json!({"jsonrpc": "2.0", "id": 1, "method": "ok", "params": {}});
        proc.write_message(&message).expect("small frame");
        let frame = proc.read_raw().expect("echoed frame");
        assert_eq!(frame, serde_json::to_vec(&message).expect("serialize"));

        proc.stop().expect("stop");
    }
}
