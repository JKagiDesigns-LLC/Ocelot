# todo — Ocelot planning and build tracker

<!-- where we left off: edit(format:
  stage: test
  image: rust:1-bookworm
  before_scri) [untranslated prose removed — this note is written in English] -->
  stage: test
  image: rust:1-bookworm
  before_scri) — That works. The issue is that `rust:1-bookworm` image doesn't come with `rustfmt` and `cli -->

Completed work:

- Phase 0: Rust workspace, pre-commit hooks, CI, security scanning.
- Phase 1: Rope-based buffer, LSP client, basic GUI shell.
- Phase 2: 100+ themes, VIM/VSCode keymaps, TOML settings persistence.
- Phase 3: `vscode.*` shim, `.ocx` importer, marketplace client, sandboxed extension host.
- Phase 4: Multi-provider AI assistant (OpenAI-compatible, Anthropic, Ollama) with async worker, chat panel, and ghost completion.
- Phase 5: Website marketplace + support ticket backend; cross-platform CI matrix and release workflow.
- Editor polish: tree-sitter syntax highlighting (Rust/JS/TS/Python), native file open/save dialogs via `rfd`.
- Support ticket polish: admin triage dashboard, bearer-token auth, SMTP notifications on new tickets/status changes/replies.

Remaining / deferred:

- GitLab CI Windows/macOS shared runners (currently depends on runner availability; GitHub Actions already covers Linux/Windows/macOS).
- Full LSP server integration and project workspace tree view.

Next user-decided step: continue with LSP integration / project workspace, or something else.

## GitLab cross-platform shared runners for Windows and macOS

- [ ] Add Windows and macOS test jobs to .gitlab-ci.yml using shared runner tags
- [ ] Use allow_failure so pipeline stays green if runners disabled
- [ ] Document runner enablement in comments
- [ ] Commit and push; report if pipeline fails due to unavailable runners
- [~] done should be installed now
