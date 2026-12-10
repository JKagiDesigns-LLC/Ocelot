# todo — Ocelot planning and build tracker

<!-- hexiel: updated 2026-12-10 12:49 -->

Where we left off:

Phases 0, 1, 2, 3, and 4 are complete and pushed (`main` @ 5f59568).

- Phase 0: repo, Rust toolchain, PolyForm Noncommercial license, GitLab→GitHub
  mirror pipeline (via `GITHUB_MIRROR_TOKEN`), pre-commit hooks with tests/lint/
  format/security, static marketing website.
- Phase 1: rope text buffer, JSON-RPC LSP client/transport, `Client` lifecycle,
  egui/eframe GUI shell.
- Phase 2: theme engine with 100+ built-in themes, keymap engine with VSCode
  and VIM bindings, TOML settings persistence, live theme/keymap switching in
  the GUI.
- Phase 3: `vscode.*` shim, `.ocx` importer, marketplace registry client,
  sandboxed child-process extension host.
- Phase 4: multi-provider AI assistant (OpenAI-compatible, Anthropic, Ollama)
  with chat panel wireframe and AI settings in `EditorSettings`.

Remaining work:

- Phase 5: public website marketplace and support ticketing integration.
- Ongoing: wire real AI completions into the editor; add tree-sitter syntax
  highlighting; implement actual file open/save dialogs.

Next actionable step: implement Phase 5 website/marketplace backend integration
or continue editor polish, per user direction.

## Ocelot Phase 5: website marketplace + support tickets, cross-platform CI

- [x] Add support ticket backend (Python Flask/FastAPI) with SQLite and email notification
- [ ] Update static website to submit tickets via API and show status lookup
- [ ] Update marketplace page to fetch real extension listings from registry API
- [ ] Add Windows and macOS CI jobs to GitLab pipeline
- [ ] Add cross-platform build/test matrix and artifacts
- [ ] Verify website pages render and commit/push
