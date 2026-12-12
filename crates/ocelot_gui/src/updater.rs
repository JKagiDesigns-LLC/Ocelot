//! Auto-update checker.
//!
//! Queries a release endpoint for the newest published version and compares it
//! with the running build. Downloading and replacing the running binary is left
//! to the platform installer: this module only reports what is available and
//! exposes the download URL so the shell can act on it.

use std::time::Duration;

/// A published release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Version string without a leading `v`, e.g. `1.4.2`.
    pub version: String,
    /// Direct download URL for this platform's archive, when published.
    pub download_url: Option<String>,
    /// Human-readable release notes.
    pub notes: String,
}

/// Errors from an update check.
#[derive(Debug)]
pub enum UpdateError {
    /// No update endpoint is configured.
    NotConfigured,
    /// The endpoint could not be reached or returned an error status.
    Network(String),
    /// The response body was not a usable release document.
    Parse(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => write!(f, "no update endpoint configured"),
            Self::Network(s) => write!(f, "update check failed: {s}"),
            Self::Parse(s) => write!(f, "invalid release document: {s}"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// Compare two dotted numeric versions.
///
/// Returns `true` when `candidate` is strictly newer than `current`. Non-numeric
/// segments compare as `0`, so a malformed version never looks like an upgrade.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    fn parse(v: &str) -> Vec<u64> {
        v.trim_start_matches('v')
            .split(['.', '-', '+'])
            .map(|part| {
                part.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    }
    let a = parse(candidate);
    let b = parse(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// The GitHub releases feed used when `OCELOT_UPDATE_URL` is not set at all.
///
/// This is the mirror repo the release pipeline publishes to, and GitHub's
/// `releases/latest` document is already the shape [`parse_release`] understands
/// (`tag_name` + `body` + `assets[].browser_download_url`), so no adapter is needed.
pub const DEFAULT_UPDATE_URL: &str =
    "https://api.github.com/repos/JKagiDesigns-LLC/Ocelot/releases/latest";

/// The update endpoint, defaulting to [`DEFAULT_UPDATE_URL`].
///
/// As with telemetry, an unset variable means "use the default" and an explicitly empty
/// value means "do not check". GitHub's API is rate-limited per IP, so refusing to call it
/// on request is a legitimate thing to want.
pub fn endpoint() -> Option<String> {
    resolve_endpoint(std::env::var("OCELOT_UPDATE_URL").ok())
}

/// Resolves the update endpoint from an optional environment value.
///
/// `None` falls back to [`DEFAULT_UPDATE_URL`]; `Some("")` (or all-whitespace) disables
/// update checks; anything else is used verbatim.
pub fn resolve_endpoint(value: Option<String>) -> Option<String> {
    match value {
        None => Some(DEFAULT_UPDATE_URL.to_string()),
        Some(v) => {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
    }
}

pub fn update_token() -> Option<String> {
    std::env::var("OCELOT_UPDATE_TOKEN")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Query `endpoint` for the newest release.
pub fn check_for_update(current_version: &str) -> Result<Option<ReleaseInfo>, UpdateError> {
    let endpoint = endpoint().ok_or(UpdateError::NotConfigured)?;
    let mut request = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        // GitHub rejects API requests without a User-Agent, and a version-bearing one makes
        // the traffic identifiable in their logs if we ever have to ask about rate limits.
        .user_agent(format!("ocelot/{current_version}"))
        .build()
        .map_err(|e| UpdateError::Network(e.to_string()))?
        .get(&endpoint);
    if let Some(token) = update_token() {
        request = request.bearer_auth(token);
    }
    let response = request
        .send()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    if !response.status().is_success() {
        return Err(UpdateError::Network(format!("HTTP {}", response.status())));
    }
    let body = response
        .text()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    let release = parse_release(&body)?;
    if is_newer(&release.version, current_version) {
        Ok(Some(release))
    } else {
        Ok(None)
    }
}

/// Parse a release document into [`ReleaseInfo`].
///
/// Accepts an object with `tag_name`/`version` plus optional `body`/`notes`, or
/// a `{"version": ...}` object directly.
pub fn parse_release(body: &str) -> Result<ReleaseInfo, UpdateError> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| UpdateError::Parse(e.to_string()))?;
    let version = value
        .get("tag_name")
        .or_else(|| value.get("version"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim_start_matches('v').to_string())
        .ok_or_else(|| UpdateError::Parse("missing version/tag_name".to_string()))?;
    if version.is_empty() {
        return Err(UpdateError::Parse("empty version".to_string()));
    }
    let notes = value
        .get("body")
        .or_else(|| value.get("notes"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok(ReleaseInfo {
        version,
        download_url: platform_download(&value),
        notes,
    })
}

/// Pick this platform's asset URL from a release document, if present.
fn platform_download(value: &serde_json::Value) -> Option<String> {
    let assets = value.get("assets")?.as_array()?;
    let needle = if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        return None;
    };
    assets.iter().find_map(|asset| {
        let name = asset.get("name")?.as_str()?;
        if name.to_lowercase().contains(needle) {
            asset
                .get("browser_download_url")
                .or_else(|| asset.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_patch_is_detected() {
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("v2.3.4", "2.3.3"));
    }

    #[test]
    fn equal_or_older_is_not_newer() {
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
    }

    #[test]
    fn malformed_version_never_upgrades() {
        assert!(!is_newer("nightly", "0.1.0"));
    }

    #[test]
    fn parses_tag_name_document() {
        let body = r#"{"tag_name":"v0.2.0","body":"notes here"}"#;
        let release = parse_release(body).expect("parse");
        assert_eq!(release.version, "0.2.0");
        assert_eq!(release.notes, "notes here");
    }

    #[test]
    fn parses_plain_version_document() {
        let body = r#"{"version":"0.3.0"}"#;
        let release = parse_release(body).expect("parse");
        assert_eq!(release.version, "0.3.0");
        assert_eq!(release.download_url, None);
    }

    #[test]
    fn missing_version_is_an_error() {
        assert!(matches!(
            parse_release(r#"{"body":"x"}"#),
            Err(UpdateError::Parse(_))
        ));
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(matches!(
            parse_release("not json"),
            Err(UpdateError::Parse(_))
        ));
    }

    #[test]
    fn unset_update_url_falls_back_to_github_releases() {
        assert_eq!(resolve_endpoint(None).as_deref(), Some(DEFAULT_UPDATE_URL));
        assert!(DEFAULT_UPDATE_URL.contains("JKagiDesigns-LLC/Ocelot"));
    }

    #[test]
    fn empty_update_url_disables_checks() {
        assert_eq!(resolve_endpoint(Some(String::new())), None);
        assert_eq!(resolve_endpoint(Some("   ".to_string())), None);
    }

    #[test]
    fn explicit_update_url_wins_and_is_trimmed() {
        assert_eq!(
            resolve_endpoint(Some("  https://example.test/rel  ".to_string())).as_deref(),
            Some("https://example.test/rel")
        );
    }

    #[test]
    fn parses_a_realistic_github_releases_latest_document() {
        // Trimmed from the actual shape GitHub returns for /releases/latest, so the field
        // names the updater reads are pinned against the real document and not a guess.
        let body = r#"{
            "url": "https://api.github.com/repos/JKagiDesigns-LLC/Ocelot/releases/1",
            "tag_name": "v0.2.0",
            "name": "Ocelot 0.2.0",
            "body": "Release notes here",
            "prerelease": false,
            "assets": [
                {
                    "name": "ocelot-0.2.0-linux-x86_64.tar.gz",
                    "browser_download_url": "https://github.com/JKagiDesigns-LLC/Ocelot/releases/download/v0.2.0/ocelot-0.2.0-linux-x86_64.tar.gz"
                }
            ]
        }"#;
        let release = parse_release(body).expect("parse real GitHub document");
        // GitHub tags carry a leading `v`; parse_release normalises it away so the
        // comparison against CARGO_PKG_VERSION (which has no prefix) is meaningful.
        assert_eq!(release.version, "0.2.0");
        assert_eq!(release.notes, "Release notes here");
        if cfg!(target_os = "linux") {
            assert!(release
                .download_url
                .as_deref()
                .expect("linux asset")
                .contains("linux-x86_64"));
        }
        assert!(is_newer(&release.version, "0.1.0"));
        assert!(!is_newer(&release.version, "0.2.0"));
    }

    #[test]
    fn selects_platform_asset() {
        let body = r#"{
            "tag_name": "v1.0.0",
            "assets": [
                {"name": "ocelot-1.0.0-windows.zip", "browser_download_url": "https://x/win.zip"},
                {"name": "ocelot-1.0.0-linux.tar.gz", "browser_download_url": "https://x/linux.tar.gz"}
            ]
        }"#;
        let release = parse_release(body).expect("parse");
        if cfg!(target_os = "linux") {
            assert_eq!(
                release.download_url.as_deref(),
                Some("https://x/linux.tar.gz")
            );
        }
    }
}
