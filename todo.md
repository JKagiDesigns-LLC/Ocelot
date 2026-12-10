# todo — Ocelot planning and build tracker

<!-- where we left off: interrupted: read(scripts/hooks/pre-commit) read(rustfmt.toml) read(scripts/setup-git-hooks.sh) read(crates/ocelot_gui/src/shell.rs) grep(^name "eframe"|"winit"|"glow"|"wgpu") -->

Completed work:

- Phase 0: Rust workspace, pre-commit hooks, CI, security scanning.
- Phase 1: Rope-based buffer, LSP client, basic GUI shell.
- Phase 2: 100+ themes, VIM/VSCode keymaps, TOML settings persistence.
- Phase 3: `vscode.*` shim, `.ocx` importer, marketplace client, sandboxed extension host.
- Phase 4: Multi-provider AI assistant (OpenAI-compatible, Anthropic, Ollama) with async worker, chat panel, and ghost completion.
- Phase 5: Website marketplace + support ticket backend; cross-platform CI matrix and release workflow.
- Editor polish: tree-sitter syntax highlighting (Rust/JS/TS/Python), native file open/save dialogs via `rfd`.
- Support ticket polish: admin triage dashboard, bearer-token auth, SMTP notifications on new tickets/status changes/replies.
- GitLab CI: added shared-runner Windows and macOS test jobs with `allow_failure: true`, fixed missing rustfmt/clippy in Linux jobs.
- LSP integration and project workspace tree view:
  - `ocelot_core::WorkspaceTree` scans directories and exposes file/dir entries.
  - `ocelot_lsp::ServerManager` maps file extensions to language-server commands and maintains per-workspace LSP clients.
  - `ocelot_gui` now has a left "Project" tree sidebar (File → Open Folder), LSP `didOpen` worker, and file-click opening.
  - Fixed flaky broken-pipe failure in `phase3_integration` test.

Remaining / deferred:

- Wait for GitLab shared runners to confirm Windows/macOS jobs execute (currently pending/running; Linux jobs fixed).
- Live diagnostics / completions from a real language server (stubbed until a server is installed/configured).

Next user-decided step: continue with anything else.

- [x] Prepare the briefing for this request:

## Build cross-platform installers

- [x] Create packaging crate with Linux .deb/.rpm/AppImage, Windows NSIS, macOS .app/.dmg scripts
- [x] Add platform assets (desktop, plist, icons, NSIS script, bundle structure)
- [x] Wire package job into .gitlab-ci.yml and release workflow
- [x] Build and test Linux installer locally

## Deploy Ocelot website and publish jkd-website apps update

- [ ] Deploy Ocelot website to ocelot-ide.com via Hostinger FTPS
- [ ] Build and deploy jkd-website with Ocelot added to apps list
