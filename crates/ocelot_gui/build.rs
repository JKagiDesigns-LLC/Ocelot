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
}
