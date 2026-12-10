//! Sandboxed child-process extension host.
//!
//! This module manages the lifecycle of an extension running as a separate
//! process. It provides a basic transport via standard I/O pipes.

use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// Errors that can occur when managing a sandboxed process.
#[derive(Debug)]
pub enum SandboxError {
    /// Failed to launch the process.
    Spawn(io::Error),
    /// I/O error during communication.
    Io(io::Error),
    /// The process exited unexpectedly.
    Exited(i32),
}

impl std::fmt::Display for SandboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SandboxError::Spawn(e) => write!(f, "failed to spawn process: {e}"),
            SandboxError::Io(e) => write!(f, "I/O error: {e}"),
            SandboxError::Exited(code) => write!(f, "process exited with code {code}"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spawn_and_stop() {
        // Use 'sleep' as a dummy long-running process
        let mut sandbox =
            Sandbox::spawn("sleep", vec!["10".to_string()]).expect("should spawn sleep");

        assert!(sandbox.stop().is_ok());
    }

    #[test]
    fn test_pipe_communication() {
        // Use 'cat' to echo back whatever we send
        let mut sandbox =
            Sandbox::spawn::<&str, Vec<&str>>("cat", vec![]).expect("should spawn cat");

        let msg = b"hello ocelot";
        sandbox.send(msg).expect("should send");

        let mut buf = vec![0u8; msg.len()];
        sandbox.read_stdout(&mut buf).expect("should read");

        assert_eq!(&buf, msg);
        sandbox.stop().ok();
    }

    #[test]
    fn test_process_exit() {
        // Use 'true' which exits immediately with 0
        let mut sandbox =
            Sandbox::spawn::<&str, Vec<&str>>("true", vec![]).expect("should spawn true");

        let code = sandbox.wait().expect("should wait");
        assert_eq!(code, 0);
    }
}
