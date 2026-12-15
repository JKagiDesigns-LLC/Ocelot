//! Ocelot editor binary entry point.
//!
//! Accepts the same shape of arguments VS Code's `code` command does: a path argument
//! opens a folder as the workspace or a file in a tab, so the editor can be launched
//! straight into a project from a terminal or a file manager. The maintenance flags
//! (`--version`, `--build-info`, `--self-update`) serve scripts and the updater's own
//! verification of a staged binary.

use ocelot_gui::{OcelotApp, Shell};

fn main() -> Result<(), eframe::Error> {
    #[cfg(unix)]
    {
        // Behave like a normal CLI when stdout closes early: piping into
        // `head` should not panic on a broken pipe.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        }
    }
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    let mut self_update = false;
    let mut demo: Option<String> = None;
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--demo" => demo = iter.next(),
            "--version" | "-V" => {
                println!("ocelot {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--build-info" => {
                println!("ocelot {}", env!("CARGO_PKG_VERSION"));
                println!("commit {}", ocelot_gui::updater::BUILD_COMMIT);
                println!("built {}", ocelot_gui::updater::build_time());
                if let Ok(exe) = std::env::current_exe() {
                    println!("exe {}", exe.display());
                }
                return Ok(());
            }
            "--self-update" => {
                self_update = true;
            }
            // Flags are ignored rather than rejected: the argument shape is paths only, and
            // refusing to start over an unrecognised flag would be worse than ignoring it.
            arg if arg.starts_with('-') => {}
            _ => paths.push(std::path::PathBuf::from(arg)),
        }
    }
    if self_update {
        return run_self_update();
    }
    let mut app = OcelotApp::default();
    app.startup_update_check();
    for path in paths {
        if let Ok(path) = std::fs::canonicalize(&path) {
            app.open_path(path);
        }
    }
    let demo_active = demo.is_some();
    if let Some(sequence) = demo {
        app.start_demo(&sequence);
    }
    let shell = Shell::new(app);
    let shell = if demo_active {
        shell.with_fullscreen(true)
    } else {
        shell
    };
    shell.run()
}

/// Check for a newer build and, when there is one, download, verify and swap it in.
///
/// Headless on purpose: this is the path a cron job or a wrapper script drives, and it
/// lets the GUI's own install step be exercised without a window.
fn run_self_update() -> Result<(), eframe::Error> {
    let current = env!("CARGO_PKG_VERSION");
    match ocelot_gui::updater::check_for_update(current) {
        Err(e) => {
            eprintln!("update check failed: {e}");
            std::process::exit(1);
        }
        Ok(None) => {
            println!(
                "up to date (build {})",
                &ocelot_gui::updater::BUILD_COMMIT
                    [..ocelot_gui::updater::BUILD_COMMIT.len().min(7)]
            );
            std::process::exit(3);
        }
        Ok(Some(release)) => {
            println!("update available: {}", release.version);
            match ocelot_gui::updater::install_update(&release) {
                Ok(update) => {
                    println!("installed {}", &update.commit[..update.commit.len().min(7)]);
                    println!("restart ocelot to apply");
                    Ok(())
                }
                Err(e) => {
                    eprintln!("install failed: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}
