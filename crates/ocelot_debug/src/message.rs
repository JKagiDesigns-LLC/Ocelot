//! Minimal DAP message types.

use serde::{Deserialize, Serialize};

/// A DAP request body.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DebugRequest {
    pub seq: i64,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<serde_json::Value>,
}

/// A DAP response body.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DebugResponse {
    pub seq: i64,
    pub request_seq: i64,
    pub success: bool,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// A DAP event body.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DebugEvent {
    pub seq: i64,
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<serde_json::Value>,
}

/// A single breakpoint location.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Breakpoint {
    pub source: String,
    pub line: u32,
}

/// Launch configuration for a debug session.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LaunchConfig {
    pub adapter_path: String,
    #[serde(default)]
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
}

impl LaunchConfig {
    /// Parse a launch configuration from JSON text.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

/// Summary state returned after launching and initializing an adapter.
#[derive(Clone, Debug, Default)]
pub struct DebugSessionInfo {
    pub adapter_path: String,
    pub program: String,
    pub breakpoints: Vec<Breakpoint>,
}
