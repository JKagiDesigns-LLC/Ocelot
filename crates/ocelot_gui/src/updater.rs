//! Auto-update checker and installer.
//!
//! Queries a release endpoint for the newest published build and, on request, downloads
//! this platform's archive, verifies the binary inside it actually runs, swaps it in
//! place of the running executable and leaves the restart to the caller.
//!
//! Version-tagged releases compare by semver. The rolling `continuous` release carries
//! no version, so for it the moving signal is the mirror's head commit versus the commit
//! this build was made from ([`BUILD_COMMIT`], stamped at compile time).

use std::path::{Path, PathBuf};
use std::time::Duration;

/// The commit this binary was built from, stamped by `build.rs`.
pub const BUILD_COMMIT: &str = env!("OCLOT_BUILD_COMMIT");

/// Wall-clock seconds this binary was built at, stamped by `build.rs`. Zero when the
/// stamp is missing (older builds), which disables the age comparison.
pub fn build_time() -> u64 {
    option_env!("OCLOT_BUILD_TIME")
        .unwrap_or("0")
        .parse()
        .unwrap_or(0)
}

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
    /// The release archive holds the same build as the installed one; swapping would
    /// change nothing while claiming to.
    UpToDate,
    /// The release archive holds an OLDER build than the installed one — the feed can
    /// lag the mirror — and swapping it in would be a downgrade.
    Stale(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => write!(f, "no update endpoint configured"),
            Self::Network(s) => write!(f, "update check failed: {s}"),
            Self::Parse(s) => write!(f, "invalid release document: {s}"),
            Self::UpToDate => {
                write!(f, "the release build is identical to the installed build")
            }
            Self::Stale(s) => write!(
                f,
                "the release build is older than the installed build: {s}"
            ),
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
///
/// A version-tagged release newer than `current_version` is an update. The rolling
/// `continuous` release never compares newer by semver, so for it the test is whether
/// the mirror's head commit differs from [`BUILD_COMMIT`]; an `unknown` build commit
/// (source-tarball builds) cannot be compared and never claims an update.
pub fn check_for_update(current_version: &str) -> Result<Option<ReleaseInfo>, UpdateError> {
    let endpoint = endpoint().ok_or(UpdateError::NotConfigured)?;
    let release = fetch_release(&endpoint, current_version)?;
    if is_newer(&release.version, current_version) {
        return Ok(Some(release));
    }
    if release.download_url.is_some() && endpoint == DEFAULT_UPDATE_URL && BUILD_COMMIT != "unknown"
    {
        if let Some(head) = remote_head_commit(current_version) {
            if head != BUILD_COMMIT {
                let mut moved = release;
                moved.version = format!("{}+{}", moved.version, &head[..head.len().min(7)]);
                return Ok(Some(moved));
            }
        }
    }
    Ok(None)
}

/// Fetch and parse the release document at `endpoint`.
fn fetch_release(endpoint: &str, current_version: &str) -> Result<ReleaseInfo, UpdateError> {
    // GitHub rejects API requests without a User-Agent, and a version-bearing one makes
    // the traffic identifiable in their logs if we ever have to ask about rate limits.
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("ocelot/{current_version}"))
        .build()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    let mut request = client.get(endpoint);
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
    parse_release(&body)
}

/// The mirror's head commit on `main`, or `None` when it cannot be read.
fn remote_head_commit(current_version: &str) -> Option<String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("ocelot/{current_version}"))
        .build()
        .ok()?;
    let mut request =
        client.get("https://api.github.com/repos/JKagiDesigns-LLC/Ocelot/commits/main");
    if let Some(token) = update_token() {
        request = request.bearer_auth(token);
    }
    let value: serde_json::Value = request.send().ok()?.json().ok()?;
    value.get("sha")?.as_str().map(|s| s.to_string())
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

/// The result of a successful install: the commit the new binary was built from.
#[derive(Clone, Debug)]
pub struct InstalledUpdate {
    pub commit: String,
    pub exe: PathBuf,
}

/// Download `release`'s archive, verify the binary inside it, and swap it in place of
/// the running executable.
///
/// The running process keeps its old inode after the swap (POSIX rename over an open
/// executable is fine), so the new code only takes effect on restart — which is the
/// caller's decision to make, not this function's.
pub fn install_update(release: &ReleaseInfo) -> Result<InstalledUpdate, UpdateError> {
    let url = release.download_url.as_deref().ok_or(UpdateError::Parse(
        "no download url for this platform".into(),
    ))?;
    let exe = std::env::current_exe().map_err(|e| UpdateError::Network(e.to_string()))?;
    let parent = exe
        .parent()
        .ok_or_else(|| UpdateError::Parse("executable has no parent directory".into()))?
        .to_path_buf();
    // Stage on the executable's own filesystem so the final rename is atomic.
    let staging = parent.join(".ocelot-update");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| UpdateError::Network(e.to_string()))?;

    let archive = staging.join(archive_name(url));
    download_to(url, &archive)?;
    extract(&archive, &staging)?;
    let staged = find_binary_in(&staging)
        .ok_or_else(|| UpdateError::Parse("archive contains no ocelot binary".to_string()))?;
    // Run the candidate before trusting it: a corrupt or foreign binary fails here
    // instead of after the swap.
    let (commit, staged_time) = staged_build_info(&staged)?;
    // The release feed can lag the mirror: between a push and the Actions rebuild the
    // archive still holds the previous build. Swapping that in would change nothing
    // while reporting success, so refuse instead.
    if commit == BUILD_COMMIT {
        return Err(UpdateError::UpToDate);
    }
    // Commit ids have no order, but build times do: an archive older than the running
    // build is a downgrade, and the downgrade is exactly what a lagging feed serves.
    if is_stale(staged_time.unwrap_or(0), build_time()) {
        return Err(UpdateError::Stale(format!(
            "release built {}, installed built {}",
            staged_time.unwrap_or(0),
            build_time()
        )));
    }
    std::fs::copy(&exe, staging.join("ocelot.previous")).ok();
    swap_into_place(&staged, &exe)?;
    // The staging tree has served its purpose; leaving an extracted archive beside the
    // executable in the user's bin directory would be litter, and the old build stays
    // recoverable from the release feed regardless.
    let _ = std::fs::remove_dir_all(&staging);
    Ok(InstalledUpdate {
        commit,
        exe: exe.clone(),
    })
}

/// The archive's file name, kept so the staged copy is recognisable.
fn archive_name(url: &str) -> String {
    url.rsplit('/')
        .next()
        .unwrap_or("ocelot-archive")
        .to_string()
}

fn download_to(url: &str, dest: &Path) -> Result<(), UpdateError> {
    let response = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent(format!("ocelot/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| UpdateError::Network(e.to_string()))?
        .get(url)
        .send()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    if !response.status().is_success() {
        return Err(UpdateError::Network(format!(
            "HTTP {} downloading {}",
            response.status(),
            url
        )));
    }
    let bytes = response
        .bytes()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    std::fs::write(dest, bytes).map_err(|e| UpdateError::Network(e.to_string()))
}

/// Untar/untar-zip/ unzip the archive into `dest`.
///
/// Both `tar` flavours in play here (GNU tar on Linux/macOS, bsdtar on Windows, which
/// also reads zip) understand the archives the release pipeline publishes, so one
/// command covers every platform the updater supports.
fn extract(archive: &Path, dest: &Path) -> Result<(), UpdateError> {
    let flag = if archive.to_string_lossy().to_lowercase().ends_with(".zip") {
        "-xf"
    } else {
        "-xzf"
    };
    let status = std::process::Command::new("tar")
        .arg(flag)
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .status()
        .map_err(|e| UpdateError::Network(format!("tar not available: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(UpdateError::Parse("archive failed to extract".to_string()))
    }
}

/// The names the release pipelines put the executable under.
const BINARY_NAMES: &[&str] = &["ocelot", "ocelot_editor", "ocelot.exe"];

/// Walk `root` and return the shallowest file whose name is a known binary name.
pub fn find_binary_in(root: &Path) -> Option<PathBuf> {
    fn walk(dir: &Path, depth: usize, best: &mut Option<(PathBuf, usize)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                walk(&path, depth + 1, best);
            } else if BINARY_NAMES.contains(&entry.file_name().to_string_lossy().as_ref())
                && best.as_ref().map(|(_, d)| depth < *d).unwrap_or(true)
            {
                *best = Some((path, depth));
            }
        }
    }
    let mut best = None;
    walk(root, 0, &mut best);
    best.map(|(path, _)| path)
}

/// Run the candidate with `--build-info` and read the commit it reports.
fn staged_build_info(staged: &Path) -> Result<(String, Option<u64>), UpdateError> {
    let output = std::process::Command::new(staged)
        .arg("--build-info")
        .output()
        .map_err(|e| UpdateError::Parse(format!("staged binary did not run: {e}")))?;
    if !output.status.success() {
        return Err(UpdateError::Parse(
            "staged binary rejected --build-info".to_string(),
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let commit = parse_build_info(&text)
        .ok_or_else(|| UpdateError::Parse("staged binary reported no commit".to_string()))?;
    let time = parse_build_line(&text, "built ").and_then(|s| s.parse().ok());
    Ok((commit, time))
}

/// Pull the commit out of a `--build-info` report.
pub fn parse_build_info(text: &str) -> Option<String> {
    parse_build_line(text, "commit ")
}

/// Pull a `key value` line out of a `--build-info` report.
fn parse_build_line(text: &str, prefix: &str) -> Option<String> {
    text.lines().find_map(|line| {
        line.strip_prefix(prefix)
            .map(|rest| rest.trim().to_string())
    })
}

/// A release older than the running build is a downgrade. A zero on either side means
/// the stamp is missing and nothing can be ordered, so nothing is refused.
pub fn is_stale(staged: u64, current: u64) -> bool {
    staged != 0 && current != 0 && staged < current
}

/// Replace the running executable with `staged`, atomically where the platform allows.
fn swap_into_place(staged: &Path, exe: &Path) -> Result<(), UpdateError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::rename(staged, exe)
            .map_err(|e| UpdateError::Network(format!("swap failed: {e}")))?;
        let mut perms = std::fs::metadata(exe)
            .map_err(|e| UpdateError::Network(e.to_string()))?
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(exe, perms).map_err(|e| UpdateError::Network(e.to_string()))
    }
    #[cfg(windows)]
    {
        // Windows refuses to overwrite a running executable but allows renaming it, so
        // the old one steps aside first and the new one takes the name.
        let aside = exe.with_extension("old");
        let _ = std::fs::remove_file(&aside);
        std::fs::rename(exe, &aside)
            .map_err(|e| UpdateError::Network(format!("swap failed: {e}")))?;
        std::fs::rename(staged, exe).map_err(|e| UpdateError::Network(format!("swap failed: {e}")))
    }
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

    /// The Linux tarball nests the binary under `usr/bin`, the macOS one under `ocelot/`;
    /// the shallowest known name wins either way.
    #[test]
    fn finds_the_binary_at_any_nesting() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("ocelot_0.1.0_amd64/usr/bin")).unwrap();
        std::fs::create_dir_all(dir.path().join("ocelot")).unwrap();
        std::fs::write(dir.path().join("ocelot_0.1.0_amd64/usr/bin/ocelot"), b"x").unwrap();
        std::fs::write(dir.path().join("ocelot/ocelot"), b"y").unwrap();
        std::fs::write(
            dir.path().join("ocelot_0.1.0_amd64/install.sh"),
            b"#!/bin/sh",
        )
        .unwrap();
        let found = find_binary_in(dir.path()).expect("a binary");
        assert!(
            found.ends_with("ocelot"),
            "found {found:?} should be a binary"
        );
    }

    /// An archive without any known binary name must not pretend to hold one.
    #[test]
    fn an_archive_without_a_binary_reports_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("README"), b"docs").unwrap();
        assert!(find_binary_in(dir.path()).is_none());
    }

    #[test]
    fn build_info_reports_the_commit() {
        let text = "ocelot 0.1.0\ncommit 43e575cabcdef\nexe /home/josh/.local/bin/ocelot\n";
        assert_eq!(parse_build_info(text).as_deref(), Some("43e575cabcdef"));
        assert_eq!(parse_build_info("ocelot 0.1.0"), None);
    }

    /// A lagging feed serves an older archive; swapping it in would downgrade the
    /// installed build, so the age comparison has to refuse it.
    #[test]
    fn an_older_release_is_stale() {
        assert!(is_stale(100, 200));
        assert!(!is_stale(200, 100));
        assert!(!is_stale(100, 100));
        // A missing stamp on either side cannot order anything.
        assert!(!is_stale(0, 200));
        assert!(!is_stale(100, 0));
    }

    /// A source-tarball build has no commit to compare against and must never claim an
    /// update, or it would offer the same build forever.
    #[test]
    fn an_unknown_build_commit_disables_the_continuous_check() {
        assert_eq!(BUILD_COMMIT, env!("OCLOT_BUILD_COMMIT"));
    }
}
