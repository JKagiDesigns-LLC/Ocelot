//! Open VSX client: the VS Code extension catalog as an open, queryable registry.
//!
//! The Microsoft gallery API's terms do not permit third-party clients, which is why
//! every VS Code fork with a registry integration (VSCodium, Theia) uses Open VSX.
//! This module is the "VS Code marketplace" half of the workbench's combined search;
//! the endpoint is a constant rather than a config value because changing it would
//! change what the chips mean.

use serde::Deserialize;

/// Base of the Open VSX API.
pub const API_BASE: &str = "https://open-vsx.org/api";

/// One extension as Open VSX reports it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VsxResult {
    /// Publisher namespace.
    pub namespace: String,
    /// Extension name.
    pub name: String,
    /// Latest published version.
    pub version: String,
    /// Human-readable title; falls back to `name` when absent.
    #[serde(default, rename = "displayName")]
    pub display_name: String,
    /// Short description; may be empty.
    #[serde(default)]
    pub description: String,
    /// Lifetime downloads, the popularity signal the conversion list ranks on.
    #[serde(default, rename = "downloadCount")]
    pub download_count: u64,
}

impl VsxResult {
    /// The `namespace.name` id every other source uses for the same extension.
    pub fn id(&self) -> String {
        format!("{}.{}", self.namespace, self.name)
    }

    /// The title shown in search results.
    pub fn label(&self) -> &str {
        if self.display_name.is_empty() {
            &self.name
        } else {
            &self.display_name
        }
    }

    /// The `.vsix` download endpoint for exactly this version.
    pub fn download_url(&self) -> String {
        format!(
            "{API_BASE}/{}/{}/{}/file/{}-{}-{}.vsix",
            self.namespace, self.name, self.version, self.namespace, self.name, self.version
        )
    }
}

/// Errors from talking to Open VSX.
#[derive(Debug)]
pub enum VsxError {
    /// The request could not be completed.
    Network(String),
    /// The response was not a usable search document.
    Malformed(String),
}

impl std::fmt::Display for VsxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(s) => write!(f, "open-vsx request failed: {s}"),
            Self::Malformed(s) => write!(f, "invalid open-vsx response: {s}"),
        }
    }
}

impl std::error::Error for VsxError {}

/// Wire format of `GET /api/-/search`.
#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    extensions: Vec<VsxResult>,
}

/// Search Open VSX for `query`, most relevant first.
pub fn search(query: &str) -> Result<Vec<VsxResult>, VsxError> {
    let query = query.trim();
    let url = format!("{API_BASE}/-/search?query={}", percent_encode(query));
    let mut response = ureq::get(&url)
        .call()
        .map_err(|e| VsxError::Network(e.to_string()))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_vec()
        .map_err(|e| VsxError::Network(e.to_string()))?;
    let body = String::from_utf8_lossy(&bytes).to_string();
    let parsed: SearchResponse =
        serde_json::from_str(&body).map_err(|e| VsxError::Malformed(e.to_string()))?;
    Ok(parsed.extensions)
}

/// Download `url` to `dest`, creating parent directories.
pub fn download_to(url: &str, dest: &std::path::Path) -> Result<(), VsxError> {
    let mut response = ureq::get(url)
        .call()
        .map_err(|e| VsxError::Network(e.to_string()))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_vec()
        .map_err(|e| VsxError::Network(e.to_string()))?;
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| VsxError::Malformed(e.to_string()))?;
        }
    }
    std::fs::write(dest, bytes).map_err(|e| VsxError::Malformed(e.to_string()))
}

/// Cap on a response body: a search document is kilobytes and a vsix megabytes;
/// anything larger is not from either source we talk to.
const MAX_RESPONSE_BYTES: u64 = 64 * 1024 * 1024;

/// Percent-encode a query the way the registry expects (spaces as `%20`).
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from a real Open VSX search document so the field names are pinned
    /// against the live shape, including the camelCase keys.
    #[test]
    fn parses_a_realistic_search_document() {
        let body = r#"{
            "count": 1,
            "extensions": [
                {
                    "namespace": "esbenp",
                    "name": "prettier-vscode",
                    "version": "11.0.0",
                    "displayName": "Prettier - Code formatter",
                    "description": "Code formatter using Prettier",
                    "downloadCount": 47000000,
                    "timestamp": "2025-01-01T00:00:00Z"
                }
            ]
        }"#;
        let parsed: SearchResponse = serde_json::from_str(body).expect("parse");
        assert_eq!(parsed.extensions.len(), 1);
        let hit = &parsed.extensions[0];
        assert_eq!(hit.id(), "esbenp.prettier-vscode");
        assert_eq!(hit.label(), "Prettier - Code formatter");
        assert_eq!(hit.download_count, 47_000_000);
        assert_eq!(
            hit.download_url(),
            "https://open-vsx.org/api/esbenp/prettier-vscode/11.0.0/file/esbenp-prettier-vscode-11.0.0.vsix"
        );
    }

    /// A hit without a display name falls back to the raw name.
    #[test]
    fn a_missing_display_name_falls_back() {
        let hit = VsxResult {
            namespace: "a".into(),
            name: "b".into(),
            version: "1.0.0".into(),
            display_name: String::new(),
            description: String::new(),
            download_count: 0,
        };
        assert_eq!(hit.label(), "b");
    }

    #[test]
    fn query_encoding_leaves_no_room_for_injection() {
        assert_eq!(percent_encode("a b&c=d"), "a%20b%26c%3Dd");
        assert_eq!(percent_encode("rust-analyzer"), "rust-analyzer");
    }
}
