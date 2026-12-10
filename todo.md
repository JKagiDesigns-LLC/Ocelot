# todo — Prepare the briefing for this request:
<!-- hexiel: updated 2026-12-10 10:48 -->

<!-- where we left off: done: Here is the plan we prepared, with the research behind it. Language decision: Rust (not Python) I picked **Rust** for Ocelot. The full reasoning is in `docs/planning/architecture-decision.md`, but the -->
  stage: test
  image: rust:1-bookworm
  before_sc) — Cleaning up the security job the multi-fallback shell line is fragile: -->

This document serves) — bash(mkdir -p docs/planning) web_search(5) running step Wire pre-commit checks into GitLab pipeline -->

- [ ] Prepare the briefing for this request:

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

## Ocelot Phase 0: repository, toolchain, and quality gates

- [x] Replace custom LICENSE with PolyForm Noncommercial 1.0.0 and update CONTRIBUTING.md
- [x] Check/install Rust toolchain (or decide Docker route)
- [x] Create Cargo workspace layout (core, gui, lsp, extension_host, ai crates)
- [x] Wire rustfmt/clippy configs and placeholder lib/main files
- [x] Install local pre-commit hooks and validate they run
- [x] Run first quality gate end-to-end (fmt, lint, test, security) and commit
- [ ] Push Phase 0 to GitHub mirror via GitLab or direct git push
- [ ] Update website to reference the known license and contributing guide
