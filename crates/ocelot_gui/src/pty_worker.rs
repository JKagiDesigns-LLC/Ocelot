//! PTY worker thread: spawns a shell under a pseudo-terminal and pumps bytes
//! between it and the terminal screen model.
//!
//! Mirrors [`crate::lsp_worker::LspWorker`]: the egui thread calls the thin
//! `write`/`resize`/`shutdown` methods, which only push a [`PtyRequest`] onto a
//! channel, and drains shell output with the non-blocking [`PtyWorker::poll_events`].

use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;

use portable_pty::{native_pty_system, CommandBuilder, PtySize};

/// Size of the stack buffer used by the reader thread for one read.
const READ_BUF_SIZE: usize = 64 * 1024;

/// Upper bound on events collected by one [`PtyWorker::poll_events`] call.
const MAX_EVENTS_PER_POLL: usize = 512;

/// Replies to the terminal queries a shell may send before it will draw a prompt.
///
/// * `ESC [ ? 62 ; c` — primary device attributes (a colour-capable VT).
/// * `ESC [ > 0 c`    — secondary device attributes.
/// * `ESC [ ? 1 ; 2 c`— another DA variant some shells probe with.
///
/// Anything a shell queries that we do not answer simply leaves that feature unnegotiated,
/// which is the normal degraded behaviour; the important part is that we answer *something*
/// so the shell does not block forever.
const TERMINAL_QUERY_RESPONSES: &[u8] = b"\x1b[?62;c\x1b[>0c\x1b[?1;2c";

/// A request sent from the UI thread to the PTY worker thread.
#[derive(Clone, Debug)]
pub enum PtyRequest {
    /// Bytes to forward to the shell's stdin.
    Write(Vec<u8>),
    /// New window size for the pty.
    Resize { cols: u16, rows: u16 },
    /// Terminate the shell and stop the worker.
    Shutdown,
}

/// Something that happened in the PTY worker; drained by the UI thread.
#[derive(Clone, Debug)]
pub enum PtyEvent {
    /// Raw bytes read from the pty master.
    Output(Vec<u8>),
    /// The shell exited, with its exit code if it was known.
    Exited(Option<i32>),
    /// The worker failed; the message is meant for display.
    Error(String),
}

/// Background worker that owns a shell process running under a pty.
pub struct PtyWorker {
    request_tx: Sender<PtyRequest>,
    event_rx: Receiver<PtyEvent>,
    reader_thread: Option<JoinHandle<()>>,
    handler_thread: Option<JoinHandle<()>>,
}

impl PtyWorker {
    /// Spawn a shell in a pty sized `cols` x `rows`.
    pub fn spawn(cols: u16, rows: u16) -> Result<PtyWorker, String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("failed to open pty: {e}"))?;

        let shell = default_shell();
        let mut cmd = CommandBuilder::new(&shell);
        // An interactive shell needs a TERM to pick its control sequences; without one the
        // prompt is emitted as if to a dumb terminal and colours/line editing misbehave.
        cmd.env("TERM", "xterm-256color");
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("failed to spawn shell: {e}"))?;
        // The slave end is no longer needed once the child holds it.
        drop(pair.slave);

        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("failed to open pty reader: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("failed to open pty writer: {e}"))?;
        let master = pair.master;

        let (request_tx, request_rx) = channel::<PtyRequest>();
        let (event_tx, event_rx) = channel::<PtyEvent>();

        // Reader thread: pump pty output into the event channel until EOF.
        let reader_tx = event_tx.clone();
        let reader_thread = std::thread::spawn(move || {
            let mut reader = reader;
            let mut buf = [0u8; READ_BUF_SIZE];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if reader_tx.send(PtyEvent::Output(buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });

        // Handler thread: apply UI requests to the pty until shutdown/close.
        let handler_thread = std::thread::spawn(move || {
            let mut writer = writer;
            let master = master;

            // Answer the terminal-identification queries an interactive shell sends on
            // startup. `fish`, and `zsh` with some plugins, write these and then block until
            // a terminal replies; behind a bare pty with nothing answering, the shell never
            // draws a prompt and the terminal looks hung. Answered from this thread because
            // it owns the writer, so there is no race with user input.
            let _ = writer.write_all(TERMINAL_QUERY_RESPONSES);
            let _ = writer.flush();
            // Runs until the UI asks for shutdown or drops the channel. It must NOT be
            // bounded by a request count: a long-lived terminal easily exceeds any fixed
            // budget of keystrokes, and stopping early would kill the user's shell.
            while let Ok(request) = request_rx.recv() {
                match request {
                    PtyRequest::Write(bytes) => {
                        if writer.write_all(&bytes).is_err() {
                            break;
                        }
                        let _ = writer.flush();
                    }
                    PtyRequest::Resize { cols, rows } => {
                        let _ = master.resize(PtySize {
                            rows,
                            cols,
                            pixel_width: 0,
                            pixel_height: 0,
                        });
                    }
                    PtyRequest::Shutdown => break,
                }
            }
            drop(writer);
            drop(master);
            let _ = child.kill();
            let exit_code = match child.wait() {
                Ok(status) => Some(status.exit_code() as i32),
                Err(_) => None,
            };
            let _ = event_tx.send(PtyEvent::Exited(exit_code));
        });

        Ok(PtyWorker {
            request_tx,
            event_rx,
            reader_thread: Some(reader_thread),
            handler_thread: Some(handler_thread),
        })
    }

    /// Forward bytes to the shell's stdin.
    pub fn write(&self, bytes: &[u8]) {
        let _ = self.request_tx.send(PtyRequest::Write(bytes.to_vec()));
    }

    /// Tell the shell its window changed size.
    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.request_tx.send(PtyRequest::Resize { cols, rows });
    }

    /// Ask the worker to terminate the shell.
    pub fn shutdown(&self) {
        let _ = self.request_tx.send(PtyRequest::Shutdown);
    }

    /// Drain any pending output/exit events without blocking.
    pub fn poll_events(&mut self) -> Vec<PtyEvent> {
        let mut out = Vec::new();
        for _ in 0..MAX_EVENTS_PER_POLL {
            match self.event_rx.try_recv() {
                Ok(event) => out.push(event),
                Err(_) => break,
            }
        }
        out
    }
}

impl Drop for PtyWorker {
    fn drop(&mut self) {
        // Best-effort teardown: never block the UI thread waiting for the shell.
        self.shutdown();
        // The reader can stay blocked on the pty and exits when the master is
        // closed by the handler thread, so it is detached rather than joined.
        self.reader_thread.take();
        if let Some(handler) = self.handler_thread.take() {
            if handler.is_finished() {
                let _ = handler.join();
            }
        }
    }
}

/// Pick the shell to run: `$SHELL` when it exists, else the platform default.
fn default_shell() -> String {
    if let Ok(shell) = std::env::var("SHELL") {
        if !shell.is_empty() && std::path::Path::new(&shell).exists() {
            return shell;
        }
    }
    if cfg!(windows) {
        "cmd.exe".to_string()
    } else {
        "/bin/sh".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_responses_cover_the_device_attribute_forms() {
        // These are the replies that stop an interactive shell blocking forever on startup.
        // Asserting the exact bytes keeps a future edit from silently dropping one.
        let s = std::str::from_utf8(TERMINAL_QUERY_RESPONSES).expect("responses are ASCII");
        assert!(s.contains("\u{1b}[?62;c"), "primary device attributes");
        assert!(s.contains("\u{1b}[>0c"), "secondary device attributes");
        assert!(s.contains("\u{1b}[?1;2c"), "alternate primary DA");
    }

    #[test]
    fn default_shell_prefers_a_real_shell_from_the_environment() {
        let shell = default_shell();
        assert!(!shell.is_empty());
        // Whatever is chosen must exist, or spawning would fail.
        assert!(
            std::path::Path::new(&shell).exists(),
            "default shell {shell} does not exist"
        );
    }

    #[test]
    fn a_shell_is_spawned_and_reports_a_prompt_or_output() {
        // End-to-end against a real pty: the shell must produce *something* rather than
        // sitting silent, which is exactly what happened before the query replies were
        // added (fish waits for a terminal to answer before drawing its prompt).
        let mut worker = match PtyWorker::spawn(80, 24) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("skipping: could not spawn a pty here: {e}");
                return;
            }
        };
        let mut bytes = 0usize;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline && bytes == 0 {
            for event in worker.poll_events() {
                match event {
                    PtyEvent::Output(b) => bytes += b.len(),
                    PtyEvent::Exited(code) => panic!("shell exited early: {code:?}"),
                    PtyEvent::Error(e) => panic!("pty error: {e}"),
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        worker.shutdown();
        assert!(bytes > 0, "the shell produced no output at all");
    }

    #[test]
    fn a_command_round_trips_through_the_pty() {
        let mut worker = match PtyWorker::spawn(80, 24) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("skipping: could not spawn a pty here: {e}");
                return;
            }
        };
        // No metacharacters, so this exercises the pty rather than shell quoting rules.
        worker.write(b"echo PTYROUNDTRIP42\n");
        let mut seen = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < deadline {
            for event in worker.poll_events() {
                if let PtyEvent::Output(b) = event {
                    seen.extend_from_slice(&b);
                }
            }
            if String::from_utf8_lossy(&seen).contains("PTYROUNDTRIP42") {
                worker.shutdown();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        worker.shutdown();
        panic!("command output never came back; got {} bytes", seen.len());
    }

    #[test]
    fn shutdown_is_idempotent_and_drop_does_not_hang() {
        let worker = match PtyWorker::spawn(80, 24) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("skipping: could not spawn a pty here: {e}");
                return;
            }
        };
        worker.shutdown();
        worker.shutdown();
        // Dropping must tear down without blocking the caller.
        let start = std::time::Instant::now();
        drop(worker);
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "drop must not block"
        );
    }

    #[test]
    fn resize_is_accepted() {
        let worker = match PtyWorker::spawn(80, 24) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("skipping: could not spawn a pty here: {e}");
                return;
            }
        };
        worker.resize(120, 40);
        worker.shutdown();
    }
}
