# todo — Prepare the briefing for this request:
<!-- hexiel: updated 2026-12-10 11:15 -->

<!-- where we left off: done: All todo steps are complete. Summary of this batch: **Neovim** `rust-analyzer`, rustfmt, clippy on save, rust treesitter, rust conform formatting configured in `~/.config/nvim/lua/plugins/lsp.lua`, -->

- [x] Prepare the briefing for this request:
- [x] 1. Write VSCode/competitor feature research doc
- [x] 2. Write Rust-vs-Python architecture decision record
- [x] 3. Write master implementation roadmap plan
- [x] 4. Add GitLab-to-GitHub mirror pipeline stage
- [x] 5. Add pre-commit hook with tests, lint, format, security
- [x] 6. Write license and contribution (PR-only) policy
- [x] 7. Scaffold marketing website with marketplace and ticket pages
- [x] 8. Wire pre-commit checks into GitLab pipeline
- [x] 9. Final plan review pass
- [x] You are carrying out ONE step of an approved plan. Do only this step.
- [x] ok show me on this chat your plan so I can review
- [x] Replace custom LICENSE with PolyForm Noncommercial 1.0.0 and update CONTRIBUTING.md
- [x] Check/install Rust toolchain (or decide Docker route)
- [x] Create Cargo workspace layout (core, gui, lsp, extension_host, ai crates)
- [x] Wire rustfmt/clippy configs and placeholder lib/main files
- [x] Install local pre-commit hooks and validate they run
- [x] Run first quality gate end-to-end (fmt, lint, test, security) and commit
- [x] Push Phase 0 to GitHub mirror via GitLab or direct git push
- [x] Update website to reference the known license and contributing guide
- [x] ok make sure you update my neovim setup and vscode for using rust too in case I…
- [x] Add Rust support to Neovim config (LSP, formatter, lint, keybindings)
- [x] Add Rust support to VSCode settings/extensions recommendations
- [x] Copy GitHub mirror variable approach from hexiel (GITHUB_MIRROR_TOKEN, HTTPS URL) into Ocelot pipeline
- [x] Commit these setup changes and push
- [x] Begin Phase 1: text buffer + LSP scaffolding
- [x] Implement async JSON-RPC transport (stdio pipe, header parsing, message framing)
- [x] Add Client struct that starts a server and sends initialize/shutdown
- [x] Add LSP message types for initialize and didOpen/didChange
- [x] Wire Client tests against a mock server binary or stdio echo
- [x] Commit and push the end-to-end transport tests
- [x] Research and select egui crate version compatible with Rust 1.80
- [x] Add ocelot_gui dependencies and minimal event loop window
- [x] Create central panel with mock tab bar and status bar
- [x] Integrate ocelot_core buffer display read-only view
- [x] Add smoke test that opens and closes window headlessly or via mock context
- [ ] Commit and push GUI scaffolding
- [ ] Add smoke test that opens and closes window headlessly or via mock context
- [ ] Commit and push GUI scaffolding
- [ ] Design theme format and build 100 built-in themes generator/validator
- [x] Implement theme engine with live switching and light/dark/high-contrast variants
- [ ] Implement keybinding engine with chord support and context/when-clauses
- [x] Add VIM mode module (normal/insert/visual, motions, registers)
- [ ] Add VSCode keymap as default with import of keybindings.json
- [ ] Add settings persistence (TOML) and wire into GUI
- [ ] Commit and push Phase 2
persistence (TOML) and wire into GUI
- [ ] Commit and push Phase 2

## Ocelot Phase 2 completion: settings persistence and theme/keymap GUI wiring

- [ ] Clean up stale duplicate todo entries
- [ ] Add TOML-based settings persistence (workspace/user settings paths)
- [ ] Wire live theme switching into OcelotApp with Visuals override
- [ ] Wire keymap resolver into OcelotApp input handling
- [ ] Add settings save/load roundtrip test and commit
- [ ] Push Phase 2 completion
