//! Embeds the commit this binary was built from.
//!
//! The rolling `continuous` release carries no version bump, so the updater cannot tell
//! builds apart by semver; it compares this commit against the mirror's head commit.
//! `OCLOT_BUILD_COMMIT` overrides the detected value (used to install a deliberate
//! stand-in for an older build); without it the repository's HEAD is used, and a
//! repository-less build (a source tarball, say) reports `unknown`, which disables the
//! commit comparison rather than guessing.

fn main() {
    let commit = std::env::var("OCLOT_BUILD_COMMIT")
        .ok()
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .or_else(|| {
            std::process::Command::new("git")
                .args(["rev-parse", "HEAD"])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| s.len() >= 7)
        })
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=OCLOT_BUILD_COMMIT={commit}");
    println!("cargo:rerun-if-env-changed=OCLOT_BUILD_COMMIT");
    // Wall-clock seconds of this build. Commit ids have no order, so the updater
    // compares build times to tell a newer release from an older one that is still
    // sitting in the feed.
    let built = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("cargo:rustc-env=OCLOT_BUILD_TIME={built}");
    // Emitting any rerun trigger switches cargo out of its default re-run-every-build
    // behavior, so the repository has to be watched explicitly: without this an
    // incremental build keeps the commit stamped by the first build of the tree, and
    // `--build-info` (and the updater's continuous check) compare against a stale id.
    println!("cargo:rerun-if-changed=.git");
}
