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
    /// For SFTP, the host part may include `user@host`.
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

    /// Extract `user` from `user@host` SFTP URLs, if present.
    pub fn username(&self) -> Option<String> {
        self.host.split_once('@').map(|(u, _)| u.to_string())
    }

    /// Hostname without the optional username prefix.
    pub fn hostname(&self) -> String {
        self.host
            .split_once('@')
            .map(|(_, h)| h.to_string())
            .unwrap_or_else(|| self.host.clone())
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

/// A single entry in a remote directory listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

/// A reusable SFTP session for browsing and editing a remote workspace.
#[cfg(feature = "ssh2")]
pub struct RemoteSession {
    sess: ssh2::Session,
}

#[cfg(feature = "ssh2")]
impl RemoteSession {
    /// Connect and authenticate to the host described by `url`.
    pub fn connect(url: &RemoteUrl) -> Result<Self, RemoteError> {
        use std::net::TcpStream;

        let username = url.username().unwrap_or_else(|| {
            std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or_else(|_| "root".to_string())
        });
        let hostname = url.hostname();
        let port = 22;
        let tcp = TcpStream::connect(format!("{}:{}", hostname, port))
            .map_err(|e| RemoteError::FetchFailed(format!("tcp connect: {e}")))?;
        let mut sess = ssh2::Session::new()
            .map_err(|e| RemoteError::FetchFailed(format!("ssh session: {e}")))?;
        sess.set_tcp_stream(tcp);
        sess.handshake()
            .map_err(|e| RemoteError::FetchFailed(format!("ssh handshake: {e}")))?;
        if let Ok(key_path) = std::env::var("SSH_PRIVATE_KEY") {
            let key = std::fs::read_to_string(key_path)
                .map_err(|e| RemoteError::FetchFailed(format!("read key: {e}")))?;
            // ssh2 exposes in-memory key auth on unix only; elsewhere the key
            // goes through a temporary file, removed right after the handshake.
            #[cfg(unix)]
            sess.userauth_pubkey_memory(&username, None, &key, None)
                .map_err(|e| RemoteError::FetchFailed(format!("key auth: {e}")))?;
            #[cfg(not(unix))]
            {
                let mut temp = std::env::temp_dir();
                temp.push(format!("ocelot-ssh-key-{}.pem", std::process::id()));
                std::fs::write(&temp, &key)
                    .map_err(|e| RemoteError::FetchFailed(format!("stage key: {e}")))?;
                let result = sess
                    .userauth_pubkey_file(&username, None, &temp, None)
                    .map_err(|e| RemoteError::FetchFailed(format!("key auth: {e}")));
                let _ = std::fs::remove_file(&temp);
                result?;
            }
        } else if let Ok(pass) = std::env::var("SSH_PASSWORD") {
            sess.userauth_password(&username, &pass)
                .map_err(|e| RemoteError::FetchFailed(format!("password auth: {e}")))?;
        } else {
            sess.userauth_agent(&username)
                .map_err(|e| RemoteError::FetchFailed(format!("agent auth: {e}")))?;
        }
        Ok(Self { sess })
    }

    fn sftp(&self) -> Result<ssh2::Sftp, RemoteError> {
        self.sess
            .sftp()
            .map_err(|e| RemoteError::FetchFailed(format!("sftp: {e}")))
    }

    /// List the contents of a remote directory.
    pub fn list_dir(&self, path: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
        let sftp = self.sftp()?;
        let entries = sftp
            .readdir(PathBuf::from(path))
            .map_err(|e| RemoteError::FetchFailed(format!("readdir: {e}")))?;
        let mut result = Vec::new();
        for (child_path, stat) in entries {
            let name = child_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if name == "." || name == ".." || name.is_empty() {
                continue;
            }
            let path_str = child_path.to_string_lossy().to_string();
            result.push(RemoteEntry {
                name,
                path: path_str,
                is_dir: stat.is_dir(),
            });
        }
        Ok(result)
    }

    /// Read a remote file as a string.
    pub fn read_file(&self, path: &str) -> Result<String, RemoteError> {
        let sftp = self.sftp()?;
        let mut file = sftp
            .open(PathBuf::from(path))
            .map_err(|e| RemoteError::FetchFailed(format!("open: {e}")))?;
        let mut content = String::new();
        use std::io::Read;
        file.read_to_string(&mut content)
            .map_err(|e| RemoteError::FetchFailed(format!("read: {e}")))?;
        Ok(content)
    }

    /// Write a string to a remote file.
    pub fn write_file(&self, path: &str, content: &str) -> Result<(), RemoteError> {
        let sftp = self.sftp()?;
        let mut file = sftp
            .create(std::path::Path::new(path))
            .map_err(|e| RemoteError::FetchFailed(format!("create: {e}")))?;
        use std::io::Write;
        file.write_all(content.as_bytes())
            .map_err(|e| RemoteError::FetchFailed(format!("write: {e}")))?;
        Ok(())
    }
}

/// Fetch the contents of a remote file.
/// HTTP/HTTPS uses reqwest; SFTP uses libssh2 when the `ssh2` feature is enabled.
pub fn fetch_remote(url: &RemoteUrl) -> Result<String, RemoteError> {
    match url.protocol {
        RemoteProtocol::Http | RemoteProtocol::Https => fetch_http(url),
        RemoteProtocol::Sftp => {
            #[cfg(feature = "ssh2")]
            {
                let session = RemoteSession::connect(url)?;
                session.read_file(&url.path)
            }
            #[cfg(not(feature = "ssh2"))]
            {
                Err(RemoteError::UnsupportedProtocol(
                    "SFTP requires the ssh2 feature (libssh2)".to_string(),
                ))
            }
        }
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

    #[test]
    fn remote_entry_dir_flag() {
        let e = RemoteEntry {
            name: "src".to_string(),
            path: "/home/u/src".to_string(),
            is_dir: true,
        };
        assert!(e.is_dir);
        assert_eq!(e.name, "src");
    }

    #[test]
    fn parses_sftp_username_and_host() {
        let url = RemoteUrl::parse("sftp://alice@server/home/alice/main.rs").unwrap();
        assert_eq!(url.username(), Some("alice".to_string()));
        assert_eq!(url.hostname(), "server");
        assert_eq!(url.path, "/home/alice/main.rs");
    }
}
