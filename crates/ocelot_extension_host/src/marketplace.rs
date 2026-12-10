//! Marketplace registry client.
//!
//! [`Registry`] is configured with a base URL and exposes [`Registry::search`],
//! [`Registry::fetch_manifest`] and [`Registry::download`] against a
//! first-party extension registry. HTTP runs over [`ureq`] (blocking, with a
//! global timeout and a hard response-size cap); the transport sits behind the
//! private [`Transport`] seam so the inline tests exercise the full
//! search/fetch/download pipeline against fixtures without touching the
//! network.

use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::ocx;

/// Upper bound on any response body; a hostile server cannot exhaust memory.
const MAX_RESPONSE_BYTES: u64 = 32 * 1024 * 1024;

/// How long a single registry request may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// One search hit from the registry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchResult {
    /// Reverse-DNS extension id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Latest published version.
    #[serde(default)]
    pub version: String,
    /// Short description; may be empty.
    #[serde(default)]
    pub description: String,
}

/// Wire format of `GET /v1/search`.
#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Vec<SearchResult>,
}

/// The registry's record for one extension.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RegistryManifest {
    /// Reverse-DNS extension id; must match the requested id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Semver version.
    pub version: String,
    /// Short description; may be empty.
    #[serde(default)]
    pub description: String,
}

/// Errors produced while talking to (or validating responses from) a registry.
#[derive(Debug)]
pub enum MarketplaceError {
    /// The configured base URL is empty or lacks an `http(s)` scheme.
    InvalidBaseUrl(String),
    /// The request failed before a response was read (DNS, TLS, timeout, ...).
    Transport(String),
    /// The registry answered with a non-success HTTP status.
    Status(u16),
    /// The response (or a downloaded package) failed parsing/validation.
    Malformed(String),
    /// Writing the downloaded package to disk failed.
    Io(std::io::Error),
}

impl std::fmt::Display for MarketplaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MarketplaceError::InvalidBaseUrl(url) => {
                write!(f, "invalid registry base url: {url:?}")
            }
            MarketplaceError::Transport(e) => write!(f, "registry transport error: {e}"),
            MarketplaceError::Status(code) => write!(f, "registry returned HTTP status {code}"),
            MarketplaceError::Malformed(m) => write!(f, "malformed registry response: {m}"),
            MarketplaceError::Io(e) => write!(f, "registry i/o error: {e}"),
        }
    }
}

impl std::error::Error for MarketplaceError {}

impl From<std::io::Error> for MarketplaceError {
    fn from(e: std::io::Error) -> Self {
        MarketplaceError::Io(e)
    }
}

/// Minimal HTTP seam: GET a full URL and return the response body bytes.
trait Transport {
    fn get(&self, url: &str) -> Result<Vec<u8>, MarketplaceError>;
}

/// The real `ureq`-backed transport.
struct UreqTransport {
    agent: ureq::Agent,
}

impl Transport for UreqTransport {
    fn get(&self, url: &str) -> Result<Vec<u8>, MarketplaceError> {
        let mut response = self.agent.get(url).call().map_err(map_ureq_error)?;
        response
            .body_mut()
            .with_config()
            .limit(MAX_RESPONSE_BYTES)
            .read_to_vec()
            .map_err(map_ureq_error)
    }
}

fn map_ureq_error(e: ureq::Error) -> MarketplaceError {
    match e {
        ureq::Error::StatusCode(code) => MarketplaceError::Status(code),
        other => MarketplaceError::Transport(other.to_string()),
    }
}

/// A registry client bound to one base URL.
pub struct Registry {
    base_url: String,
    transport: Box<dyn Transport>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Registry {
    /// Connect to `base_url`, e.g. `https://registry.example.com`.
    ///
    /// A trailing `/` is trimmed so request paths append cleanly; the scheme
    /// must be `http` or `https`.
    pub fn new(base_url: &str) -> Result<Self, MarketplaceError> {
        let trimmed = base_url.trim().trim_end_matches('/');
        let has_scheme = trimmed.starts_with("http://") || trimmed.starts_with("https://");
        if !has_scheme || trimmed.len() <= "http://".len() {
            return Err(MarketplaceError::InvalidBaseUrl(base_url.to_string()));
        }
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(REQUEST_TIMEOUT))
                .build(),
        );
        Ok(Self {
            base_url: trimmed.to_string(),
            transport: Box::new(UreqTransport { agent }),
        })
    }

    /// Swap the HTTP layer for a fixture transport (tests only).
    #[cfg(test)]
    fn with_transport(base_url: &str, transport: Box<dyn Transport>) -> Self {
        Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            transport,
        }
    }

    /// List registry entries whose id or name contains `query`
    /// (case-insensitive); an empty query returns everything.
    pub fn search(&self, query: &str) -> Result<Vec<SearchResult>, MarketplaceError> {
        let query = query.trim();
        let path = format!("/v1/search?q={}", percent_encode(query));
        let body = self.get(&path)?;
        let response: SearchResponse = parse_json(&body)?;
        let needle = query.to_lowercase();
        Ok(response
            .results
            .into_iter()
            .filter(|entry| {
                needle.is_empty()
                    || entry.id.to_lowercase().contains(&needle)
                    || entry.name.to_lowercase().contains(&needle)
            })
            .collect())
    }

    /// Fetch the registry's manifest record for `id`.
    pub fn fetch_manifest(&self, id: &str) -> Result<RegistryManifest, MarketplaceError> {
        let id = require_non_empty(id, "extension id")?;
        let path = format!("/v1/extensions/{}/manifest", percent_encode(id));
        let body = self.get(&path)?;
        let manifest: RegistryManifest = parse_json(&body)?;
        require_non_empty(&manifest.id, "manifest.id")?;
        require_non_empty(&manifest.name, "manifest.name")?;
        require_non_empty(&manifest.version, "manifest.version")?;
        if manifest.id != id {
            return Err(MarketplaceError::Malformed(format!(
                "requested {id:?} but registry returned {:?}",
                manifest.id
            )));
        }
        Ok(manifest)
    }

    /// Download the package for `id@version` to `dest`.
    ///
    /// The bytes are validated as a well-formed `.ocx` archive whose manifest
    /// matches the requested id and version *before* anything is written to
    /// disk, so a bogus or substituted package never lands at `dest`.
    pub fn download(
        &self,
        id: &str,
        version: &str,
        dest: impl AsRef<Path>,
    ) -> Result<(), MarketplaceError> {
        let id = require_non_empty(id, "extension id")?;
        let version = require_non_empty(version, "version")?;
        let path = format!(
            "/v1/extensions/{}/versions/{}/package",
            percent_encode(id),
            percent_encode(version)
        );
        let bytes = self.get(&path)?;
        let manifest = ocx::read_manifest(std::io::Cursor::new(&bytes))
            .map_err(|e| MarketplaceError::Malformed(format!("invalid package: {e}")))?;
        if manifest.id != id || manifest.version != version {
            return Err(MarketplaceError::Malformed(format!(
                "package is {}@{} but {}@{version} was requested",
                manifest.id, manifest.version, id
            )));
        }

        let dest = dest.as_ref();
        if let Some(parent) = dest.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(dest, &bytes)?;
        Ok(())
    }

    /// GET `path` (registry-relative, e.g. `/v1/search?q=x`) via the transport.
    fn get(&self, path: &str) -> Result<Vec<u8>, MarketplaceError> {
        let url = format!("{}{}", self.base_url, path);
        self.transport.get(&url)
    }
}

fn require_non_empty<'a>(value: &'a str, what: &str) -> Result<&'a str, MarketplaceError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(MarketplaceError::Malformed(format!(
            "{what} must not be empty"
        )));
    }
    Ok(value)
}

fn parse_json<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, MarketplaceError> {
    serde_json::from_slice(body)
        .map_err(|e| MarketplaceError::Malformed(format!("invalid JSON: {e}")))
}

/// Percent-encode a URL path/query component, keeping only RFC 3986
/// unreserved characters (`A-Z a-z 0-9 - _ . ~`) literal.
fn percent_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0f) as usize] as char);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    const SEARCH_JSON: &str = r#"{
        "results": [
            {"id": "com.example.linter", "name": "Super Lint", "version": "2.0.0", "description": "lints"},
            {"id": "com.example.theme", "name": "Dark Theme", "version": "1.0.0", "description": ""}
        ]
    }"#;

    const MANIFEST_JSON: &str = r#"{"id": "com.example.hello", "name": "Hello", "version": "1.2.3", "description": "greets"}"#;

    const PACKAGE_MANIFEST: &str = r#"
id = "com.example.hello"
name = "Hello"
version = "1.2.3"

[provenance]
source = "marketplace:fixture"
imported_at = "2026-01-01T00:00:00Z"
"#;

    /// A canned fixture response.
    enum Fx {
        Bytes(Vec<u8>),
        Status(u16),
    }

    impl Fx {
        fn json(s: &str) -> Self {
            Fx::Bytes(s.as_bytes().to_vec())
        }
    }

    /// Transport over static fixtures: the first route prefix matching the URL
    /// wins, an unknown URL is a 404 — no network involved. Every URL it saw
    /// is recorded through a cloneable handle so tests can assert the exact
    /// request construction.
    struct Fixture {
        routes: Vec<(String, Fx)>,
        seen: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    }

    /// Build a fixture transport and a handle to the URLs it receives.
    fn fixture(routes: Vec<(&str, Fx)>) -> (Fixture, std::rc::Rc<std::cell::RefCell<Vec<String>>>) {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let transport = Fixture {
            routes: routes
                .into_iter()
                .map(|(prefix, fx)| (prefix.to_string(), fx))
                .collect(),
            seen: std::rc::Rc::clone(&seen),
        };
        (transport, seen)
    }

    impl Transport for Fixture {
        fn get(&self, url: &str) -> Result<Vec<u8>, MarketplaceError> {
            self.seen.borrow_mut().push(url.to_string());
            // Route prefixes are paths; strip scheme + authority first.
            let path = url
                .split_once("://")
                .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
                .unwrap_or(url);
            match self
                .routes
                .iter()
                .find(|(prefix, _)| path.starts_with(prefix))
            {
                Some((_, Fx::Bytes(bytes))) => Ok(bytes.clone()),
                Some((_, Fx::Status(code))) => Err(MarketplaceError::Status(*code)),
                None => Err(MarketplaceError::Status(404)),
            }
        }
    }

    fn registry(routes: Vec<(&str, Fx)>) -> Registry {
        let (transport, _seen) = fixture(routes);
        Registry::with_transport("https://registry.test", Box::new(transport))
    }

    fn package_zip(manifest: &str) -> Vec<u8> {
        let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        writer
            .start_file(ocx::MANIFEST_FILE, SimpleFileOptions::default())
            .expect("start manifest entry");
        writer
            .write_all(manifest.as_bytes())
            .expect("write manifest");
        writer.finish().expect("finish zip").into_inner()
    }

    fn temp_dest(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ocelot-mkt-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn new_rejects_invalid_base_urls() {
        for bad in [
            "",
            "registry.test",
            "ftp://registry.test",
            "https://",
            "http://",
        ] {
            let err = Registry::new(bad).expect_err("invalid url");
            assert!(
                matches!(err, MarketplaceError::InvalidBaseUrl(_)),
                "{bad:?}: {err}"
            );
        }
        // Trailing slash is accepted and trimmed.
        let reg = Registry::new("https://registry.test/").expect("valid url");
        assert_eq!(reg.base_url, "https://registry.test");
    }

    #[test]
    fn requests_join_base_and_path_exactly_once() {
        // Base with trailing slash: `with_transport` trims it, so each URL is
        // exactly base + path with no duplicate separator.
        let (transport, seen) = fixture(vec![("/v1/search", Fx::json(SEARCH_JSON))]);
        let reg = Registry::with_transport("https://registry.test/", Box::new(transport));

        reg.search("rust tools").expect("search");
        let err = reg
            .fetch_manifest("com.example.hello")
            .expect_err("no manifest route");
        assert!(matches!(err, MarketplaceError::Status(404)), "{err}");

        assert_eq!(
            seen.borrow().as_slice(),
            [
                "https://registry.test/v1/search?q=rust%20tools",
                "https://registry.test/v1/extensions/com.example.hello/manifest",
            ],
            "query must be percent-encoded, base joined with a single slash"
        );
    }

    #[test]
    fn percent_encodes_unreserved_only() {
        assert_eq!(percent_encode("Safe-1.2_~"), "Safe-1.2_~");
        assert_eq!(percent_encode("a b&c=d"), "a%20b%26c%3Dd");
        assert_eq!(percent_encode("café"), "caf%C3%A9");
    }

    #[test]
    fn search_returns_all_for_blank_query_and_filters_otherwise() {
        let reg = registry(vec![("/v1/search", Fx::json(SEARCH_JSON))]);

        let all = reg.search("  ").expect("all");
        assert_eq!(all.len(), 2);

        let hits = reg.search("LINT").expect("filter");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].id, "com.example.linter");
        assert_eq!(hits[0].version, "2.0.0");

        let none = reg.search("no-such-extension").expect("none");
        assert!(none.is_empty());
    }

    #[test]
    fn search_rejects_malformed_json() {
        for bad in [
            "not json",
            r#"{"results": 5}"#,
            r#"{"results": [{"id": 1}]}"#,
            "",
        ] {
            let reg = registry(vec![("/v1/search", Fx::json(bad))]);
            let err = reg.search("x").expect_err("malformed");
            assert!(
                matches!(err, MarketplaceError::Malformed(_)),
                "{bad:?}: {err}"
            );
        }
    }

    #[test]
    fn transport_errors_propagate() {
        let reg = registry(vec![("/v1/search", Fx::Status(503))]);
        let err = reg.search("x").expect_err("status");
        assert!(matches!(err, MarketplaceError::Status(503)), "{err}");

        // Unknown route falls through to 404.
        let reg = registry(vec![]);
        let err = reg.search("x").expect_err("404");
        assert!(matches!(err, MarketplaceError::Status(404)), "{err}");
    }

    #[test]
    fn fetch_manifest_parses_registry_record() {
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/manifest",
            Fx::json(MANIFEST_JSON),
        )]);
        let m = reg.fetch_manifest("com.example.hello").expect("manifest");
        assert_eq!(m.id, "com.example.hello");
        assert_eq!(m.name, "Hello");
        assert_eq!(m.version, "1.2.3");
        assert_eq!(m.description, "greets");
    }

    #[test]
    fn fetch_manifest_rejects_bad_records() {
        // Missing required fields.
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/manifest",
            Fx::json(r#"{"id": "com.example.hello"}"#),
        )]);
        let err = reg
            .fetch_manifest("com.example.hello")
            .expect_err("missing fields");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");

        // Registry returned a different extension than requested.
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/manifest",
            Fx::json(r#"{"id": "com.other.thing", "name": "T", "version": "1.0.0"}"#),
        )]);
        let err = reg
            .fetch_manifest("com.example.hello")
            .expect_err("id mismatch");
        assert!(err.to_string().contains("com.example.hello"), "{err}");

        // Empty id is rejected before any request is made.
        let reg = registry(vec![]);
        let err = reg.fetch_manifest("   ").expect_err("empty id");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");

        // Non-JSON body.
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/manifest",
            Fx::json("<html>gateway error</html>"),
        )]);
        let err = reg
            .fetch_manifest("com.example.hello")
            .expect_err("html body");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");
    }

    #[test]
    fn download_writes_valid_package_to_dest() {
        let bytes = package_zip(PACKAGE_MANIFEST);
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/versions/1.2.3/package",
            Fx::Bytes(bytes.clone()),
        )]);
        let dest = temp_dest("ok.ocx");
        let _ = std::fs::remove_file(&dest);

        reg.download("com.example.hello", "1.2.3", &dest)
            .expect("download");
        let written = std::fs::read(&dest).expect("read back");
        assert_eq!(written, bytes);

        // The written archive is importable through the .ocx importer.
        let m = ocx::import(&dest).expect("import downloaded package");
        assert_eq!(m.id, "com.example.hello");
        assert_eq!(m.version, "1.2.3");

        let _ = std::fs::remove_file(&dest);
    }

    #[test]
    fn download_rejects_package_that_does_not_match_request() {
        // id mismatch: valid package, wrong extension.
        let bytes = package_zip(PACKAGE_MANIFEST);
        let reg = registry(vec![(
            "/v1/extensions/com.other.thing/versions/1.2.3/package",
            Fx::Bytes(bytes.clone()),
        )]);
        let dest = temp_dest("mismatch.ocx");
        let _ = std::fs::remove_file(&dest);
        let err = reg
            .download("com.other.thing", "1.2.3", &dest)
            .expect_err("id mismatch");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");
        assert!(
            !dest.exists(),
            "nothing may be written when the package does not match"
        );

        // version mismatch.
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/versions/9.9.9/package",
            Fx::Bytes(bytes.clone()),
        )]);
        let err = reg
            .download("com.example.hello", "9.9.9", &dest)
            .expect_err("version mismatch");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");
        assert!(!dest.exists());

        // Not a zip at all.
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/versions/1.2.3/package",
            Fx::Bytes(b"definitely not a zip".to_vec()),
        )]);
        let err = reg
            .download("com.example.hello", "1.2.3", &dest)
            .expect_err("garbage bytes");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");
        assert!(!dest.exists());
    }

    #[test]
    fn download_rejects_empty_arguments_and_propagates_status() {
        let reg = registry(vec![]);
        let dest = temp_dest("never.ocx");
        let err = reg.download("", "1.0.0", &dest).expect_err("empty id");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");
        let err = reg
            .download("com.example.hello", "  ", &dest)
            .expect_err("empty version");
        assert!(matches!(err, MarketplaceError::Malformed(_)), "{err}");
        assert!(!dest.exists());

        let reg = registry(vec![("/v1/extensions", Fx::Status(500))]);
        let err = reg
            .download("com.example.hello", "1.0.0", &dest)
            .expect_err("status");
        assert!(matches!(err, MarketplaceError::Status(500)), "{err}");
    }

    #[test]
    fn download_creates_missing_parent_directories() {
        let bytes = package_zip(PACKAGE_MANIFEST);
        let reg = registry(vec![(
            "/v1/extensions/com.example.hello/versions/1.2.3/package",
            Fx::Bytes(bytes),
        )]);
        let dest = temp_dest("nested").join("deep").join("hello.ocx");

        reg.download("com.example.hello", "1.2.3", &dest)
            .expect("download into new directory");
        assert!(dest.is_file(), "package written into fresh directory");

        let _ = std::fs::remove_dir_all(temp_dest("nested"));
    }
}
