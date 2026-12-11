//! Cross-platform packaging entry point for Ocelot.
//!
//! Run with `cargo run -p ocelot_packaging -- --target <triple>`.

use std::path::PathBuf;

#[derive(Debug)]
struct Args {
    target: String,
    binary_dir: PathBuf,
    out_dir: PathBuf,
    version: String,
}

fn parse_args() -> Args {
    let mut target = None;
    let mut binary_dir = None;
    let mut out_dir = None;
    let mut version = env!("CARGO_PKG_VERSION").to_string();
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--target" => target = iter.next(),
            "--binary-dir" => binary_dir = iter.next().map(PathBuf::from),
            "--out-dir" => out_dir = iter.next().map(PathBuf::from),
            "--version" => version = iter.next().unwrap_or_default(),
            _ => {}
        }
    }
    let target = target.unwrap_or_else(|| {
        let host = std::env::var("HOST").unwrap_or_default();
        if host.is_empty() {
            String::from("x86_64-unknown-linux-gnu")
        } else {
            host
        }
    });
    let binary_dir = binary_dir.unwrap_or_else(|| PathBuf::from("target/release"));
    let out_dir = out_dir.unwrap_or_else(|| PathBuf::from("dist"));
    Args {
        target,
        binary_dir,
        out_dir,
        version,
    }
}

fn main() {
    let args = parse_args();
    println!("packaging ocelot {} for {}", args.version, args.target);

    std::fs::create_dir_all(&args.out_dir).expect("create out dir");

    match args.target.as_str() {
        "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu" => package_linux(&args),
        "x86_64-pc-windows-msvc" => package_windows(&args),
        "aarch64-apple-darwin" | "x86_64-apple-darwin" => package_macos(&args),
        _ => {
            eprintln!("unsupported target: {}", args.target);
            std::process::exit(1);
        }
    }
}

fn binary_name(target: &str) -> &'static str {
    if target.contains("windows") {
        "ocelot.exe"
    } else {
        "ocelot"
    }
}

/// Public archive name, exactly as the website advertises it.
fn archive_name(target: &str) -> &'static str {
    match target {
        "x86_64-unknown-linux-gnu" => "ocelot-linux-x64.tar.gz",
        "aarch64-unknown-linux-gnu" => "ocelot-linux-arm64.tar.gz",
        "x86_64-pc-windows-msvc" => "ocelot-windows-x64.zip",
        "aarch64-apple-darwin" => "ocelot-macos-arm64.tar.gz",
        "x86_64-apple-darwin" => "ocelot-macos-x64.tar.gz",
        _ => "ocelot-unknown.tar.gz",
    }
}

fn command_exists(cmd: &str) -> bool {
    std::process::Command::new("which")
        .arg(cmd)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn package_linux(args: &Args) {
    let arch = if args.target.contains("aarch64") {
        "arm64"
    } else {
        "amd64"
    };
    let deb_dir = args
        .out_dir
        .join(format!("ocelot_{}_{}", args.version, arch));
    let ctrl = deb_dir.join("DEBIAN/control");
    std::fs::create_dir_all(ctrl.parent().unwrap()).expect("control dir");

    let bin_dir = deb_dir.join("usr/bin");
    let share_dir = deb_dir.join("usr/share");
    let app_dir = share_dir.join("applications");
    let icon_dir = share_dir.join("pixmaps");
    std::fs::create_dir_all(&bin_dir).expect("bin dir");
    std::fs::create_dir_all(&app_dir).expect("app dir");
    std::fs::create_dir_all(&icon_dir).expect("icon dir");

    let src = args.binary_dir.join("ocelot_editor");
    let dst = bin_dir.join(binary_name(&args.target));
    std::fs::copy(src, dst).expect("copy binary");

    std::fs::write(
        app_dir.join("ocelot.desktop"),
        include_str!("../assets/linux/ocelot.desktop"),
    )
    .expect("desktop file");
    std::fs::write(icon_dir.join("ocelot.svg"), ICON_SVG.as_bytes()).expect("icon");

    std::fs::write(
        &ctrl,
        format!(
            "Package: ocelot\nVersion: {}\nSection: editors\nPriority: optional\nArchitecture: {}\nMaintainer: Josh Kagie <josh@kagie.design>\nDescription: Ocelot code editor\n",
            args.version, arch
        ),
    )
    .expect("control file");

    if command_exists("dpkg-deb") {
        let deb = args
            .out_dir
            .join(format!("ocelot-{}-{}.deb", args.version, arch));
        run(
            "dpkg-deb",
            ["--build", deb_dir.to_str().unwrap(), deb.to_str().unwrap()],
        );
        println!("created {}", deb.display());
    }

    // Always build a portable tarball as well (works on any distro).
    let tar = args.out_dir.join(archive_name(&args.target));
    std::fs::write(
        deb_dir.join("install.sh"),
        include_str!("../assets/linux/install.sh"),
    )
    .expect("install script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(deb_dir.join("install.sh"), perms).expect("chmod install.sh");
    }
    run(
        "tar",
        [
            "-czf",
            tar.to_str().unwrap(),
            "-C",
            args.out_dir.to_str().unwrap(),
            deb_dir.file_name().unwrap().to_str().unwrap(),
        ],
    );
    println!(
        "created {} (install with the included install.sh)",
        tar.display()
    );
}

fn package_windows(args: &Args) {
    // Placeholder: NSIS requires Windows tooling.  The CI job builds the
    // portable zip; a real installer would call makensis here.
    println!(
        "windows packaging stub: would create {} on a Windows runner",
        archive_name(&args.target)
    );
}

fn package_macos(args: &Args) {
    // Placeholder: macOS .app bundle + hdiutil require macOS.  The CI job
    // builds a tarball; a real .dmg would run on a macOS runner.
    println!(
        "macos packaging stub: would create {} on a macOS runner",
        archive_name(&args.target)
    );
}

fn run(program: &str, args: impl IntoIterator<Item = impl AsRef<std::ffi::OsStr>>) {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    let status = cmd.status().expect("run command");
    if !status.success() {
        eprintln!("{} failed", program);
        std::process::exit(1);
    }
}

const ICON_SVG: &str = include_str!("../assets/logo.svg");

#[cfg(test)]
mod tests {
    use super::archive_name;

    #[test]
    fn archive_names_match_website() {
        assert_eq!(
            archive_name("x86_64-unknown-linux-gnu"),
            "ocelot-linux-x64.tar.gz"
        );
        assert_eq!(
            archive_name("x86_64-pc-windows-msvc"),
            "ocelot-windows-x64.zip"
        );
        assert_eq!(
            archive_name("aarch64-apple-darwin"),
            "ocelot-macos-arm64.tar.gz"
        );
        assert_eq!(
            archive_name("x86_64-apple-darwin"),
            "ocelot-macos-x64.tar.gz"
        );
    }
}
