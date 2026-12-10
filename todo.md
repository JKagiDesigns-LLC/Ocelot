# todo — Ocelot planning and build tracker

<!-- hexiel: updated 2026-12-10 12:55 -->

Completed phases:

- Phase 0: Rust workspace, PolyForm Noncommercial license, GitLab→GitHub mirror
  pipeline, pre-commit hooks with tests/lint/format/security, static website.
- Phase 1: rope buffer, JSON-RPC LSP transport and client, egui/eframe GUI shell.
- Phase 2: 100+ built-in themes, VSCode/VIM keymap engine, TOML settings,
  live GUI switching.
- Phase 3: `vscode.*` shim, `.ocx` importer, marketplace registry client,
  sandboxed child-process extension host.
- Phase 4: multi-provider AI assistant (OpenAI-compatible, Anthropic, Ollama)
  with chat panel wireframe and AI settings.
- Phase 5: FastAPI support ticket backend with SQLite, website ticket form /
  status lookup, marketplace dynamic listing, GitHub Actions cross-platform CI.

Remaining polish / future work:

- Wire real AI inline completions into the editor.
- Add tree-sitter syntax highlighting.
- Implement file open/save dialogs and project workspace browsing.
- Add GitLab CI Windows/macOS runners if GitLab shared runners are available.
- Add support backend email notifications and admin triage UI.
- Publish a downloadable release build for Linux/Windows/macOS.

Next step per user direction.

## Ocelot Phase 5: website marketplace + support tickets, cross-platform CI

- [x] Add support ticket backend (Python FastAPI) with SQLite
- [x] Update static website to submit tickets via API and show status lookup
- [x] Update marketplace page to fetch extension listings via JavaScript
- [x] Add GitHub Actions cross-platform build/test matrix (Linux/Windows/macOS)
- [x] Verify website pages render and commit/push
- [ ] Add GitLab CI Windows/macOS runners (deferred — depends on runner availability)
- [ ] Build release artifacts for Linux/Windows/macOS

## Ocelot release artifacts: cross-platform binary builds

- [x] Add GitHub Actions release workflow for Linux/Windows/macOS binaries
- [x] Build and test Linux release binary locally
- [x] Add release packaging (zip/tar) and artifact upload
- [x] Update website download links to reference release artifacts
- [ ] Commit and push release workflow

## Editor polish: AI completions, tree-sitter highlighting, file dialogs

- [ ] Wire real AI inline ghost completions in the editor buffer
- [ ] Add tree-sitter syntax highlighting crate and hook into GUI
- [ ] Implement file open/save dialogs via rfd and project workspace browsing
- [ ] Commit and push editor polish

## Finalize remaining polish + deferred CI items

- [ ] Add GitLab CI Windows/macOS runner placeholders (deferred until runners available)
- [ ] Verify release workflow is committed and pushed
- [ ] Wire real async AI inline completion in the editor with tokio runtime
- [ ] Commit and push final polish
- [ ] Update todo.md to reflect final state and push
