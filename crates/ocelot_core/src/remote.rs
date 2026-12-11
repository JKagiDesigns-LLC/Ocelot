//! Remote file providers for Ocelot.
//!
//! Supports HTTP(S) file fetching and scaffolds SFTP URLs. SFTP is left as a
//! stub because it requires libssh2 system headers; HTTP works out of the box.

use std::path::PathBuf;

/// Supported remote protocols.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteProtocol {
    Http,
    Https,
    Sftp,
}

/// Parsed remote file URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteUrl {
    pub protocol: RemoteProtocol,
    pub host: String,
    pub path: String,
}

/// Errors when opening remote files.
#[derive(Debug, PartialEq, Eq)]
pub enum RemoteError {
    ParseError(String),
    UnsupportedProtocol(String),
    FetchFailed(String),
}

impl std::fmt::Display for RemoteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ParseError(s) => write!(f, "parse error: {s}"),
            Self::UnsupportedProtocol(s) => write!(f, "unsupported protocol: {s}"),
            Self::FetchFailed(s) => write!(f, "fetch failed: {s}"),
        }
    }
}

impl std::error::Error for RemoteError {}

impl RemoteUrl {
    /// Parse a remote URL string into a typed representation.
    pub fn parse(url: &str) -> Result<Self, RemoteError> {
        let (protocol, rest) = url
            .split_once("://")
            .ok_or_else(|| RemoteError::ParseError("missing ://".to_string()))?;
        let protocol = match protocol {
            "http" => RemoteProtocol::Http,
            "https" => RemoteProtocol::Https,
            "sftp" => RemoteProtocol::Sftp,
            other => return Err(RemoteError::UnsupportedProtocol(other.to_string())),
        };
        let (host, path) = match rest.split_once('/') {
            Some((h, p)) => (h.to_string(), format!("/{}", p)),
            None => (rest.to_string(), "/".to_string()),
        };
        if host.is_empty() {
            return Err(RemoteError::ParseError("missing host".to_string()));
        }
        Ok(RemoteUrl {
            protocol,
            host,
            path,
        })
    }

    /// Build a display name for tabs.
    pub fn display_name(&self) -> String {
        let name = PathBuf::from(&self.path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "remote".to_string());
        format!("{}://{}/{}", self.scheme(), self.host, name)
    }

    fn scheme(&self) -> &'static str {
        match self.protocol {
            RemoteProtocol::Http => "http",
            RemoteProtocol::Https => "https",
            RemoteProtocol::Sftp => "sftp",
        }
    }
}

/// Fetch the contents of a remote file.
/// HTTP/HTTPS uses reqwest; SFTP returns a stub error.
pub fn fetch_remote(url: &RemoteUrl) -> Result<String, RemoteError> {
    match url.protocol {
        RemoteProtocol::Http | RemoteProtocol::Https => fetch_http(url),
        RemoteProtocol::Sftp => Err(RemoteError::UnsupportedProtocol(
            "SFTP requires libssh2; stub implementation".to_string(),
        )),
    }
}

fn fetch_http(url: &RemoteUrl) -> Result<String, RemoteError> {
    let full = format!("{}://{}{}", url.scheme(), url.host, url.path);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| RemoteError::FetchFailed(e.to_string()))?;
    let response = client
        .get(&full)
        .send()
        .map_err(|e| RemoteError::FetchFailed(e.to_string()))?;
    if !response.status().is_success() {
        return Err(RemoteError::FetchFailed(format!(
            "HTTP {}",
            response.status()
        )));
    }
    response
        .text()
        .map_err(|e| RemoteError::FetchFailed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_https_url() {
        let url = RemoteUrl::parse("https://example.com/foo/bar.txt").unwrap();
        assert_eq!(url.protocol, RemoteProtocol::Https);
        assert_eq!(url.host, "example.com");
        assert_eq!(url.path, "/foo/bar.txt");
    }

    #[test]
    fn parses_sftp_url() {
        let url = RemoteUrl::parse("sftp://server/home/user/file.rs").unwrap();
        assert_eq!(url.protocol, RemoteProtocol::Sftp);
        assert_eq!(url.host, "server");
        assert_eq!(url.path, "/home/user/file.rs");
    }

    #[test]
    fn rejects_missing_scheme() {
        assert!(matches!(
            RemoteUrl::parse("example.com/foo"),
            Err(RemoteError::ParseError(_))
        ));
    }

    #[test]
    fn display_name_uses_last_path_segment() {
        let url = RemoteUrl::parse("https://example.com/foo/bar.txt").unwrap();
        assert_eq!(url.display_name(), "https://example.com/bar.txt");
    }
}
