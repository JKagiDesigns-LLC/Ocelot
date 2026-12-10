# Ocelot Master Implementation Roadmap

- **Status:** Planned (plan step 3 of 9)
- **Date:** 2026-12-10
- **Depends on:**
  - `docs/planning/research-features.md` — competitor feature matrix (VSCode,
    Zed, Lapce, Fleet, Sublime Text) and the planning checklist this roadmap
    is built against.
  - `docs/planning/architecture-decision.md` — ADR accepting Rust (native
    GUI, in-process LSP client, VSCode-extension compatibility shim, `.ocx`
    marketplace format). Every phase below inherits that stack decision.
- **Scope:** Documentation plan only. No code is written until all planning
  documents are complete.

## Overview

Six phases (0–5). Each phase has an entry dependency on the previous phase
unless noted; phase 5 (website) can start in parallel with phase 3 once the
`.ocx` manifest format is frozen. Milestones are binary: a phase is done when
its acceptance checks pass.

```
Phase 0 (setup) ──> Phase 1 (editor shell + LSP) ──> Phase 2 (theming/keybindings)
                                                        │
                                                        v
                        Phase 3 (extension host + marketplace) ──> Phase 4 (AI assistant)
                                                        │
Phase 5 (website/tickets) <── (parallel from format freeze in Phase 3)
```

---

## Phase 0 — Repository & Toolchain Setup

**Goal:** A reproducible Rust workspace and quality gate before feature code.

**Work items**

- Cargo workspace layout (core engine, GUI shell, LSP client, extension host
  crates as separate members, per the ADR's module split).
- CI parity: GitLab `test` stage fills in the `lint` and `test` placeholder
  jobs with `cargo fmt --check`, `clippy`, `cargo test`; `mirror` stage
  already pushes to GitHub after green on the default branch.
- Local hooks installed via `scripts/setup-git-hooks.sh` (shellcheck,
  staged-aware rust/python checks, tests, gitleaks, cargo-audit per
  `.pre-commit-config.yaml`).
- `rustfmt` + `clippy -D warnings` as merge requirements; ruff for Python
  tooling scripts.

**Milestone M0:** `cargo test` green in CI; pre-commit hook runs clean on a
fresh clone; mirror job pushes the default branch to GitHub.

**Dependencies:** none.

---

## Phase 1 — Editor Shell + LSP

**Goal:** A usable single-window editor with real language support.

**Work items**

- Text buffer: rope-based incremental structure, multi-cursor, undo/redo,
  virtualized rendering for million-line files (performance targets from
  `research-features.md` §4).
- Native GUI shell (egui/Slint per ADR): window, tabbed editors, split
  panes, command palette, status bar, integrated terminal emulator.
- Syntax highlighting pipeline (tree-sitter style incremental parsing).
- In-process LSP client (JSON-RPC over stdio/socket, one async task per
  server), per ADR decision item 3: discovery, lifecycle, diagnostics,
  completion, go-to-definition, hover, rename.
- File tree, workspace folders, fuzzy file/symbol search, settings files.

**Milestone M1:** Open a medium repo, edit with sub-10 ms keystroke
latency, get diagnostics/completions from at least two language servers;
terminal runs shell commands; large-file open (≥ 1 M lines) stays
responsive — the checklist items in `research-features.md`.

**Dependencies:** M0; stack confirmed by `architecture-decision.md`.

---

## Phase 2 — Theming & Keybindings (100 themes, VIM/VSCode modes)

**Goal:** Customization parity with VSCode.

**Work items**

- Theme engine: token-based color scheme format, live theme switching,
  light/dark/high-contrast variants; ship **100 built-in themes** generated
  from a palette source with CI validation (contrast checks in hooks).
- Keybinding engine: chord support, context/when-clauses, JSON
  keybinding files with user overrides.
- **VIM mode** (modal editing: normal/insert/visual, motions, registers) as
  a built-in first-party module.
- **VSCode keybinding mode**: default map mirroring VSCode's commands so
  muscle memory transfers; import of a user's `keybindings.json`.
- UI accent/customization settings mirroring VSCode workbench options.

**Milestone M2:** A user can switch any of the 100 themes live, run in VIM
mode or VSCode keymap mode, and persist both in settings.

**Dependencies:** M1 (needs the workbench UI and settings system).

---

## Phase 3 — Extension Host + Marketplace

**Goal:** Third-party extensibility with the ADR's compatibility layer.

**Work items**

- `vscode.*` API shim (commands, workspace, languages, windows,
  TextDocument content changes) per ADR decision item 4.
- Sandboxed extension host: isolated worker (child-process + seccomp),
  IPC bridge, per-extension lifecycle and restart.
- `.vsix` importer translating packages to the first-party **`.ocx`**
  format (signed archives, manifest, semver, provenance — ADR decision
  item 5). **Format freeze here unblocks Phase 5.**
- Marketplace registry client: install/update/search, version resolution,
  signature verification; local dev registration for unsigned extensions.

**Milestone M3:** A popular unmodified (or minimally ported) VSCode
extension installs and runs sandboxed from `.ocx`; extension API calls
round-trip over IPC; malicious-extension smoke test cannot escape the
sandbox.

**Dependencies:** M2 (extensions contribute themes/keybindings).

---

## Phase 4 — AI-Agnostic Copilot-Style Assistant

**Goal:** Inline completion and chat with pluggable providers (parity with
VSCode/Copilot per `research-features.md` §2, but vendor-neutral).

**Work items**

- Provider abstraction: OpenAI-compatible, Anthropic, local (Ollama/
  llama.cpp) and custom-endpoint backends behind one trait.
- Inline ghost-text completions (debounced, context-window assembly from
  open files + cursor neighborhood), accept/reject UX.
- Chat side panel: workspace-context prompts, slash commands, diff-preview
  apply of suggested edits.
- Settings for API keys/endpoints, rate limits, telemetry opt-out (secret
  storage integrated with the gitleaks/audit hooks policy).

**Milestone M4:** Autocomplete and chat work against at least two providers
plus one local model, with completions under a perceptible-latency budget.

**Dependencies:** M3 (shipped as a built-in extension exercising the host).

---

## Phase 5 — Website, Marketplace Front-End & Support Tickets

**Goal:** Public site with extension listings and a ticket system.

**Work items**

- Marketing site (feature pages reflecting the research matrix, docs,
  download page serving the release binary).
- Marketplace website: browse/search `.ocx` listings, version history,
  publisher pages, install counts — data sourced from the Phase 3 registry.
- Support ticket system: account-light submission (email-verified),
  categorized tickets (bug/extension/support), status tracking, admin
  triage view; stored in a local database with backup.
- License/contribution surfacing: `LICENSE` and `CONTRIBUTING.md` (PR-only
  flow) rendered on the site; security contact via the existing hooks'
  findings pipeline.

**Milestone M5:** A visitor can download Ocelot, browse/install-list an
extension, and file a ticket that appears in the triage view.

**Dependencies:** `.ocx` format freeze (end of Phase 3); can proceed in
parallel with Phase 4.

---

## Cross-Cutting Milestones & Risks

| ID | Milestone | Blocking risk |
|----|-----------|---------------|
| M0 | CI + hooks green, GitHub mirror live | CI placeholder jobs never filled in |
| M1 | Editor shell + LSP usable | Text-rendering slippage → ADR's documented Tauri fallback |
| M2 | 100 themes, VIM + VSCode keymaps | Theme generation/validation volume |
| M3 | Extension host, VSIX→OCX, sandbox | API-surface breadth of the `vscode.*` shim |
| M4 | Pluggable AI assistant | Provider API churn; keep abstraction narrow |
| M5 | Website + marketplace + tickets | Ticket system scope creep — keep MVP triage-only |

**Quality gates (every phase):** format → lint → unit tests → e2e →
security hooks (gitleaks, cargo-audit) must pass before any commit lands,
per `.pre-commit-config.yaml` and the CI `test` stage.

**Next planning steps:** this document is step 3 of 9; remaining steps add
the marketing/website scaffold, hook/test detail, and a final review pass
over all `docs/planning/` documents before code begins.
