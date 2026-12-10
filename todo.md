# todo — Ocelot planning and build tracker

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

Remaining / deferred:

- Full LSP server integration and project workspace tree view.
- Wait for GitLab shared runners to confirm Windows/macOS jobs execute (currently pending/running; Linux jobs fixed).

Next user-decided step: continue with LSP integration / project workspace, or something else.
