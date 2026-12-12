//! First-party `.ocx` package format and VSIX importer.
//!
//! `.ocx` is an archive with a `extension.toml` manifest carrying the
//! extension id, semver version and provenance metadata. The importer
//! accepts `.vsix` (zip) packages and validates them into an
//! [`ExtensionManifest`]; signing and re-packing land in a later step.

use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use zip::ZipArchive;

/// Root-level manifest file required inside every `.ocx` / `.vsix` archive.
pub const MANIFEST_FILE: &str = "extension.toml";

/// Provenance recorded at import time: where the package came from and when
/// it was ingested.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Provenance {
    /// Human-readable origin (marketplace slug, URL, or `local`).
    pub source: String,
    /// ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`) of the import.
    pub imported_at: String,
}

/// The validated `extension.toml` manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ExtensionManifest {
    /// Reverse-DNS extension id, e.g. `com.example.hello`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Semver version (`MAJOR.MINOR.PATCH` with optional pre-release).
    pub version: String,
    /// Provenance entry for the package.
    pub provenance: Provenance,
    /// Events that trigger activation of the extension.
    #[serde(default)]
    pub activation_events: Vec<String>,
    /// Contributions this extension makes to the workbench.
    #[serde(default)]
    pub contributes: Option<Contributes>,
}

/// Contributions an extension can make to the workbench.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct Contributes {
    pub commands: Option<Vec<ExtensionCommand>>,
    pub themes: Option<Vec<ExtensionTheme>>,
    pub keybindings: Option<Vec<ExtensionKeybinding>>,
}

/// A command contributed by an extension.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct ExtensionCommand {
    pub command: String,
    pub title: String,
    pub category: Option<String>,
}

/// A theme contributed by an extension.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct ExtensionTheme {
    pub id: String,
    pub label: String,
    pub path: String,
}

/// A keybinding contributed by an extension.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct ExtensionKeybinding {
    pub key: String,
    pub command: String,
    #[serde(default)]
    pub when: Option<String>,
}

/// Errors produced while reading or validating a package.
#[derive(Debug)]
pub enum OcxError {
    /// The archive could not be opened or read.
    Io(std::io::Error),
    /// `extension.toml` is missing or malformed.
    Manifest(String),
    /// A manifest field failed validation.
    InvalidField(String, String),
    /// An archive entry uses an unsafe (zip-slip) path.
    UnsafePath(String),
}

impl std::fmt::Display for OcxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OcxError::Io(e) => write!(f, "archive i/o error: {e}"),
            OcxError::Manifest(e) => write!(f, "invalid manifest: {e}"),
            OcxError::InvalidField(field, why) => {
                write!(f, "invalid manifest field `{field}`: {why}")
            }
            OcxError::UnsafePath(p) => write!(f, "unsafe archive path: {p:?}"),
        }
    }
}

impl std::error::Error for OcxError {}

impl From<std::io::Error> for OcxError {
    fn from(e: std::io::Error) -> Self {
        OcxError::Io(e)
    }
}

impl From<zip::result::ZipError> for OcxError {
    fn from(e: zip::result::ZipError) -> Self {
        match e {
            zip::result::ZipError::Io(io) => OcxError::Io(io),
            other => OcxError::Manifest(format!("zip error: {other}")),
        }
    }
}

/// Read `extension.toml` from a package archive and validate it.
///
/// Every archive entry path is checked for zip-slip (absolute paths, `..`
/// components, Windows prefixes/roots) before the manifest is parsed, so an
/// unsafe package is rejected even when the manifest itself looks fine.
pub fn read_manifest<R: std::io::Read + std::io::Seek>(
    reader: R,
) -> Result<ExtensionManifest, OcxError> {
    let mut archive = ZipArchive::new(reader)?;

    let mut manifest_raw = String::new();
    let mut found = false;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name()?.into_owned();
        check_safe_path(&name)?;
        if name == MANIFEST_FILE {
            entry
                .read_to_string(&mut manifest_raw)
                .map_err(|e| OcxError::Manifest(format!("could not read {MANIFEST_FILE}: {e}")))?;
            found = true;
        }
    }
    if !found {
        return Err(OcxError::Manifest(format!("missing {MANIFEST_FILE}")));
    }

    let manifest: ExtensionManifest = toml::from_str(&manifest_raw)
        .map_err(|e| OcxError::Manifest(format!("could not parse {MANIFEST_FILE}: {e}")))?;
    validate(&manifest)?;
    Ok(manifest)
}

/// Import a `.vsix` / `.ocx` package from disk, returning its manifest.
///
/// Signing and re-packing into the final `.ocx` container happen in a later
/// step; today import means: open, path-check, parse, validate.
pub fn import(path: impl AsRef<Path>) -> Result<ExtensionManifest, OcxError> {
    let file = std::fs::File::open(path.as_ref())?;
    read_manifest(std::io::BufReader::new(file))
}

/// Reject zip-slip: absolute paths, `.`/`..` components, drive-letter
/// prefixes and UNC/Windows roots.
fn check_safe_path(name: &str) -> Result<(), OcxError> {
    let unsafe_path = |reason: &str| {
        Err(OcxError::InvalidField(
            "archive_path".to_string(),
            format!("{name:?} {reason}"),
        ))
    };
    if name.starts_with('/') {
        return unsafe_path("is absolute");
    }
    if name.starts_with('\\') {
        return unsafe_path("starts with a backslash");
    }
    for segment in name.split(['/', '\\']) {
        if segment == ".." {
            return unsafe_path("contains a `..` component");
        }
        if segment.ends_with(':') || (segment.len() == 2 && segment.as_bytes()[1] == b':') {
            return unsafe_path("contains a Windows drive prefix");
        }
    }
    Ok(())
}

/// Validate manifest fields: non-empty id/name, reverse-DNS id shape,
/// strict semver version, non-empty provenance source and an ISO-8601
/// UTC-shaped timestamp.
fn validate(m: &ExtensionManifest) -> Result<(), OcxError> {
    if m.id.is_empty() {
        return Err(OcxError::InvalidField(
            "id".into(),
            "must not be empty".into(),
        ));
    }
    if m.name.is_empty() {
        return Err(OcxError::InvalidField(
            "name".into(),
            "must not be empty".into(),
        ));
    }
    if !is_reverse_dns(&m.id) {
        return Err(OcxError::InvalidField(
            "id".into(),
            format!(
                "{:?} must be reverse-DNS with at least two dot-separated segments",
                m.id
            ),
        ));
    }
    if !is_semver(&m.version) {
        return Err(OcxError::InvalidField(
            "version".into(),
            format!("{:?} is not MAJOR.MINOR.PATCH semver", m.version),
        ));
    }
    if m.provenance.source.is_empty() {
        return Err(OcxError::InvalidField(
            "provenance.source".into(),
            "must not be empty".into(),
        ));
    }
    if !is_iso8601_utc(&m.provenance.imported_at) {
        return Err(OcxError::InvalidField(
            "provenance.imported_at".into(),
            format!(
                "{:?} must be YYYY-MM-DDTHH:MM:SSZ",
                m.provenance.imported_at
            ),
        ));
    }
    Ok(())
}

fn is_reverse_dns(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    segments.len() >= 2
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// Strict-enough semver check: `MAJOR.MINOR.PATCH[-pre][+build]` with
/// numeric, non-leading-zero core segments and non-empty dot-separated
/// identifier lists.
fn is_semver(v: &str) -> bool {
    let core_end = v.find(['-', '+']).unwrap_or(v.len());
    let core: Vec<&str> = v[..core_end].split('.').collect();
    if core.len() != 3 {
        return false;
    }
    let core_ok = core.iter().all(|p| {
        !p.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
            && !(p.len() > 1 && p.starts_with('0'))
    });
    if !core_ok {
        return false;
    }
    let valid_idents = |s: &str| {
        !s.is_empty()
            && s.split('.').all(|id| {
                !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
    };

    let rest = &v[core_end..];
    if let Some(pre) = rest.strip_prefix('-') {
        let (pre, build) = match pre.split_once('+') {
            Some((p, b)) => (p, Some(b)),
            None => (pre, None),
        };
        if !valid_idents(pre) {
            return false;
        }
        return build.map(valid_idents).unwrap_or(true);
    }
    if let Some(build) = rest.strip_prefix('+') {
        return valid_idents(build);
    }
    // core_end is either end-of-string or a suffix marker handled above.
    rest.is_empty()
}

/// `YYYY-MM-DDTHH:MM:SSZ` shape check (structural only, not a calendar).
fn is_iso8601_utc(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 20 {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    digits(0..4)
        && b[4] == b'-'
        && digits(5..7)
        && b[7] == b'-'
        && digits(8..10)
        && b[10] == b'T'
        && digits(11..13)
        && b[13] == b':'
        && digits(14..16)
        && b[16] == b':'
        && digits(17..19)
        && b[19] == b'Z'
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    const GOOD_MANIFEST: &str = r#"
id = "com.example.hello"
name = "Hello"
version = "1.2.3"
activation_events = ["onCommand:hello.sayHi"]

[provenance]
source = "marketplace:ocelot-official"
imported_at = "2026-01-01T00:00:00Z"

[contributes]
commands = [{ command = "hello.sayHi", title = "Say Hi" }]
"#;

    fn build_zip(entries: &[(&str, &str)]) -> Cursor<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            writer.start_file(*name, opts).expect("start file");
            writer.write_all(data.as_bytes()).expect("write entry");
        }
        Cursor::new(writer.finish().expect("finish zip").into_inner())
    }

    fn with_manifest(manifest: &str) -> Cursor<Vec<u8>> {
        build_zip(&[(MANIFEST_FILE, manifest), ("README.md", "# hi")])
    }

    #[test]
    fn imports_valid_manifest() {
        let m = read_manifest(with_manifest(GOOD_MANIFEST)).expect("valid manifest");
        assert_eq!(m.id, "com.example.hello");
        assert_eq!(m.version, "1.2.3");
        assert_eq!(m.provenance.source, "marketplace:ocelot-official");
        assert_eq!(m.provenance.imported_at, "2026-01-01T00:00:00Z");
        assert!(m
            .activation_events
            .contains(&"onCommand:hello.sayHi".to_string()));
        let commands = m.contributes.unwrap().commands.unwrap();
        assert_eq!(commands[0].command, "hello.sayHi");
        assert_eq!(commands[0].title, "Say Hi");
    }

    #[test]
    fn rejects_missing_manifest() {
        let zip = build_zip(&[("README.md", "# hi")]);
        assert!(matches!(read_manifest(zip), Err(OcxError::Manifest(_))));
    }

    #[test]
    fn rejects_malformed_manifest() {
        let zip = with_manifest("not toml [");
        let err = read_manifest(zip).expect_err("malformed");
        assert!(matches!(err, OcxError::Manifest(_)), "{err}");
    }

    #[test]
    fn rejects_zip_slip_before_parsing() {
        // Manifest itself is valid, but the archive contains `../evil`.
        let zip = build_zip(&[(MANIFEST_FILE, GOOD_MANIFEST), ("../evil.sh", "rm -rf /")]);
        let err = read_manifest(zip).expect_err("zip-slip");
        assert!(matches!(err, OcxError::InvalidField(_, _)), "{err}");
        assert!(err.to_string().contains(".."), "{err}");
    }

    #[test]
    fn rejects_absolute_path() {
        let zip = build_zip(&[(MANIFEST_FILE, GOOD_MANIFEST), ("/etc/passwd", "x")]);
        let err = read_manifest(zip).expect_err("absolute path");
        assert!(err.to_string().contains("absolute"), "{err}");
    }

    #[test]
    fn rejects_bad_id() {
        for bad in [
            "",
            "no-dots",
            "1bad.example",
            "bad..example",
            "bad segment.example",
        ] {
            let m = format!(
                "id = \"{bad}\"\nname = \"N\"\nversion = \"1.0.0\"\n\n[provenance]\nsource = \"local\"\nimported_at = \"2026-01-01T00:00:00Z\"\n"
            );
            let err = read_manifest(with_manifest(&m)).expect_err("bad id");
            assert!(
                matches!(&err, OcxError::InvalidField(field, _) if field == "id"),
                "{bad}: {err}"
            );
        }
    }

    #[test]
    fn rejects_bad_versions() {
        for bad in ["1", "1.2", "1.2.x", "01.2.3", "1.2.3.4", ""] {
            let m = format!(
                "id = \"com.example.n\"\nname = \"N\"\nversion = \"{bad}\"\n\n[provenance]\nsource = \"local\"\nimported_at = \"2026-01-01T00:00:00Z\"\n"
            );
            let err = read_manifest(with_manifest(&m)).expect_err("bad version");
            assert!(
                matches!(&err, OcxError::InvalidField(field, _) if field == "version"),
                "{bad}: {err}"
            );
        }
    }

    #[test]
    fn accepts_semver_prerelease_and_build() {
        for good in [
            "1.0.0",
            "0.0.1",
            "10.20.30",
            "1.0.0-rc.1",
            "1.0.0+build.5",
            "1.0.0-rc.1+exp.sha.5114f85",
        ] {
            assert!(is_semver(good), "expected valid: {good}");
        }
    }

    #[test]
    fn rejects_bad_provenance() {
        let missing = "id = \"com.example.n\"\nname = \"N\"\nversion = \"1.0.0\"\n";
        let err = read_manifest(with_manifest(missing)).expect_err("missing provenance");
        assert!(matches!(err, OcxError::Manifest(_)), "{err}");

        let bad_time = with_manifest(&GOOD_MANIFEST.replace("2026-01-01T00:00:00Z", "yesterday"));
        let err = read_manifest(bad_time).expect_err("bad timestamp");
        assert!(err.to_string().contains("imported_at"), "{err}");

        let empty_source = with_manifest(&GOOD_MANIFEST.replace("marketplace:ocelot-official", ""));
        let err = read_manifest(empty_source).expect_err("empty source");
        assert!(err.to_string().contains("provenance.source"), "{err}");
    }

    #[test]
    fn import_reads_file_from_disk() {
        let dir = std::env::temp_dir().join(format!("ocelot-ocx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("hello.vsix");
        let bytes = with_manifest(GOOD_MANIFEST).into_inner();
        std::fs::write(&path, bytes).expect("write zip");

        let m = import(&path).expect("import");
        assert_eq!(m.id, "com.example.hello");
        assert_eq!(m.version, "1.2.3");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_missing_file_is_io_error() {
        let err = import("/nonexistent/definitely-missing.vsix").expect_err("missing file");
        assert!(matches!(err, OcxError::Io(_)), "{err}");
    }
}
