# todo — Ocelot planning and build tracker

<!-- where we left off: Ocelot VS Code parity: terminal, settings, extensions panels committed and pushed as 2b1c2b1. Pre-commit gate passed. Next gaps: rendered syntax highlighting, branch switcher in SCM, undo/redo stack, debugging. — done: Briefing: Ocelot 1-for-1 VS Code feature parity Repo: `/mnt/storage/code/Public/Applications/ocelot` (Rust workspace, branch `main`, HEAD `6904d897ad3a`, dirty file). Prior turn already -->

Current batch:

- [x] Implement Ocelot telemetry sender + collector service in support_api
- [x] Add VS Code-style git/SVN source control panel to Ocelot
- [x] Add buy-me-a-coffee donate link to Ocelot website
- [x] Run full pre-commit gate and commit/push all Ocelot changes
- [x] Deploy updated Ocelot website to ocelot-ide.com
- [x] Commit/push jkd-ops telemetry viewer
- [x] Commit/push kithly (glimpse) and shootshelf gallery image fixes

Done earlier today:

- Created `ocelot_telemetry` database + `telemetry_events` table on pg-shared.
- Fixed jkd-ops 1-minute logout bug.

## Push Ocelot website changes and fix jkd-ops errors

- [x] Push latest Ocelot website changes
- [x] Fix jkd-ops 503 DB unreachable error
- [x] Fix signing bug causing <1min logout
- [x] ok so add the kithly info and restart the application to jave the fixes take ef…

## Add kithly env and redeploy jkd-ops

- [x] Add KITHLY_DB_* to production .env.forVPS
- [x] Redeploy jkd-ops container with loaded images
- [x] Verify kithly post-media returns 200 with valid token

## Ocelot: complete VS Code functionality + website SEO/geo

- [x] Explore current VS Code panel and website state
- [x] Define 'rest of VS Code functionality' gaps with user confirmation
- [x] Implement remaining source-control features (diff, commit, branch, push/pull, etc.)
- [x] Add proper SEO to Ocelot website
- [x] Add geo/localization to Ocelot website
- [x] Run lint/format/tests and commit/push
- [x] Prepare the briefing for this request:

## Ocelot VS Code 1:1 parity

- [x] Inventory current Ocelot features vs VS Code
- [x] Prioritize missing VS Code features with user-visible gaps
- [x] Implement top-priority missing features
- [x] Add tests for new features
- [x] Run pre-commit gate and deploy/commit

## Ocelot VS Code parity: multi-file tabs + global search

- [x] Implement multi-file tab bar in ocelot_gui app.rs
- [x] Implement global search panel (workspace search by filename + content)
- [x] Add core support where needed (open buffers list, workspace search)
- [x] Add tests for new pure logic
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: terminal + settings + extensions UI

- [x] Implement integrated terminal panel (pseudo-terminal + shell spawning)
- [x] Implement settings UI panel with searchable key/value editor
- [x] Implement extensions panel listing installed + available extensions
- [x] Add keybindings/commands for terminal, settings, extensions panels
- [x] Add tests for pure logic where possible
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: syntax highlighting, SCM branches, undo/redo

- [x] Implement actual rendered syntax highlighting in editor using tree-sitter spans
- [x] Add branch list + branch switch/create/checkout to SCM panel
- [x] Implement undo/redo stack per buffer with Ctrl+Z/Ctrl+Y keybindings
- [ ] Add tests for new pure logic
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: undo/redo + debug stub

- [x] Implement undo/redo stack in Buffer with Ctrl+Z/Ctrl+Y bindings
- [x] Add debug panel placeholder and run/debug command palette entries
- [x] Add unit tests for undo/redo stack
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: split editor panes + extension marketplace install

- [x] Implement split editor panes (vertical/horizontal split + close)
- [x] Implement extension marketplace search/install via Registry client
- [x] Add command palette entries for split and marketplace install
- [x] Add tests for pure helpers
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: split editor panes + auto-indent + LSP hover

- [ ] Implement actual split editor pane layout (vertical/horizontal)
- [x] Add auto-indent on newline for brace languages
- [x] Add LSP hover/completion rendering in editor popup
- [ ] Add tests for new pure logic
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: LSP hover/completion rendering + split panes

- [x] Add LSP request/response support for hover and completion
- [x] Render hover tooltip and completion popup in editor
- [x] Implement actual vertical split editor layout
- [ ] Add tests for pure helpers
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: actual split editor panes

- [ ] Add EditorView pane model and replace active_file_index with panes list
- [ ] Implement split editor command to duplicate current view
- [ ] Render split panes side by side with per-pane tab bars
- [ ] Add close-pane and switch-pane support
- [x] Add unit tests for pane model logic
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: active pane switching + LSP completion list

- [x] Add active pane switching commands and click-to-focus
- [x] Render LSP completion items as a selectable popup list
- [ ] Add tests for completion item parsing
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: LSP completion list + extension install/run

- [ ] Parse LSP completion JSON into a structured CompletionItem list
- [ ] Render completion popup in editor with selectable items
- [x] Add extension install/run UI connecting Registry + ExtensionHost
- [ ] Add tests for completion parsing and install helpers
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: auto-install downloaded extensions + debug stub

- [ ] After Registry::download, read downloaded .ocx manifest and spawn extension automatically
- [ ] Add install-and-run helper and update UI Install button to use it
- [ ] Add minimal debug adapter stub (start/stop/status) command palette entries
- [ ] Add tests for install-and-run helper
- [ ] Run pre-commit gate and commit/push
