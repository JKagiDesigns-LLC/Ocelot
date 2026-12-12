//! Integration test: import an `.ocx` fixture, then start and stop a
//! sandboxed worker started from the imported manifest.

use std::io::Write;

use ocelot_extension_host::sandbox::{HostProcess, SandboxError};
use ocelot_extension_host::{ocx, vscode_api};
use serde_json::json;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const MANIFEST: &str = r#"
id = "com.example.hello"
name = "Hello"
version = "1.2.3"

[provenance]
source = "marketplace:ocelot-official"
imported_at = "2026-01-01T00:00:00Z"
"#;

/// A worker that answers the first JSON-RPC request then exits; like a real
/// extension it receives its id through `OCELOT_EXTENSION_ID`.
fn worker_script() -> &'static str {
    // Read the request first so the host's pipe is still open when we reply;
    // otherwise a slow writer may see BrokenPipe on CI runners.
    "read line; printf '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"pong\"}\\n'; exit 0"
}

#[test]
fn import_fixture_and_run_sandboxed_host() {
    // 1. Build the .ocx fixture on disk (same shape as the ocx unit tests).
    let dir = std::env::temp_dir().join(format!("ocelot-int-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let fixture = dir.join("hello.ocx");
    {
        let mut writer = ZipWriter::new(std::fs::File::create(&fixture).expect("create zip"));
        let opts = SimpleFileOptions::default();
        writer
            .start_file(ocx::MANIFEST_FILE, opts)
            .expect("start manifest entry");
        writer
            .write_all(MANIFEST.as_bytes())
            .expect("write manifest");
        writer.finish().expect("finish zip");
    }

    // 2. Import it: zip-slip check, parse, validate.
    let manifest = ocx::import(&fixture).expect("import fixture");
    assert_eq!(manifest.id, "com.example.hello");
    assert_eq!(manifest.version, "1.2.3");

    // 3. Start a sandboxed worker from the imported manifest, round-trip one
    //    request over JSON-RPC, then stop it.
    let mut host = HostProcess::new("sh", ["-c", worker_script()]);
    host.start(&manifest).expect("start worker");
    assert!(host.is_running());
    assert_eq!(host.extension_id(), Some("com.example.hello"));

    let result = host
        .request("ocelot/ping", json!({"ping": true}))
        .expect("request");
    assert_eq!(result, json!("pong"));

    let code = host.stop().expect("stop worker");
    assert!(!host.is_running());
    // The worker may have exited on its own (0) or still be running when
    // stop kills it (-1); both are valid reaps.
    assert!(code == 0 || code == -1, "unexpected exit code {code}");

    // Stopping again fails loudly instead of silently succeeding.
    let err = host.stop().expect_err("stop twice");
    assert!(matches!(err, SandboxError::NotRunning), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn re_exports_expose_the_phase3_surface() {
    // The four public modules and their re-exports compile as one surface.
    let _manifest: ocelot_extension_host::ExtensionManifest =
        ocelot_extension_host::ExtensionManifest {
            id: "com.example.reexport".to_string(),
            name: "Reexport".to_string(),
            version: "0.1.0".to_string(),
            provenance: ocelot_extension_host::Provenance {
                source: "local".to_string(),
                imported_at: "2026-01-01T00:00:00Z".to_string(),
            },
            activation_events: Vec::new(),
            contributes: None,
        };

    let registry =
        ocelot_extension_host::Registry::new("https://registry.example.com").expect("registry url");
    let _ = registry;

    let mut commands = vscode_api::commands::CommandRegistry::new();
    commands
        .register(
            "hello.world",
            Box::new(|_args: &[String]| Ok("ok".to_string())),
        )
        .expect("register");
    assert_eq!(commands.len(), 1);

    let mut host = ocelot_extension_host::ExtensionHost::new();
    assert!(!host.is_active("com.example.reexport"));
    host.stop_extension("com.example.reexport")
        .expect("stop missing is fine");
}
