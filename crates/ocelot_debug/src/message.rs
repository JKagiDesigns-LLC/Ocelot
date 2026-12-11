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
