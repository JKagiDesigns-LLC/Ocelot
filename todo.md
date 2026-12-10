# todo — Prepare the briefing for this request:
<!-- hexiel: updated 2026-12-10 10:59 -->

<!-- where we left off: bash(git diff todo.md | head -40) — read(/mnt/storage/code/Public/Applications/hexiel/.gitlab-ci.yml) done: Here is the plan we prepared, with the research behind it. Language decision: Rust (not Python) I picked **Rust** for Ocelot. -->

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

## Ocelot Phase 1 continuation: LSP transport and client lifecycle

- [x] Implement async JSON-RPC transport (stdio pipe, header parsing, message framing)
- [x] Add Client struct that starts a server and sends initialize/shutdown
- [x] Add LSP message types for initialize and didOpen/didChange
- [ ] Wire Client tests against a mock server binary or stdio echo
- [ ] Commit and push the end-to-end transport tests
