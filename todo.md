# todo — Ocelot planning and build tracker

<!-- where we left off: Ocelot VS Code parity: auto-install/run marketplace extensions committed as 8cacaf3, todo reconciled as 3c98096. Pre-commit gate passed. Remaining major gaps: horizontal split orientation, fine cursor-position LSP requests, real debug adapter protocol. — Ocelot VS Code parity: terminal, settings, extensions panels committed and pushed as 2b1c2b1. Pre-commit gate passed. Next gaps: rendered syntax highlighting, branch switcher in SCM, undo/redo stack, -->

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
- [x] Implement integrated terminal panel (pseudo-terminal + shell spawning)
- [x] Implement settings UI panel with searchable key/value editor
- [x] Implement extensions panel listing installed + available extensions
- [x] Add keybindings/commands for terminal, settings, extensions panels
- [x] Add tests for pure logic where possible
- [x] Run pre-commit gate and commit/push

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

- [x] After Registry::download, read downloaded .ocx manifest and spawn extension automatically
- [x] Add install-and-run helper and update UI Install button to use it
- [ ] Add minimal debug adapter stub (start/stop/status) command palette entries
- [ ] Add tests for install-and-run helper
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: horizontal split orientation

- [x] Add SplitOrientation enum and orientation field to pane model
- [x] Add toggle split orientation command and keybinding
- [x] Update render_panes to lay out horizontal vs vertical
- [x] Add tests for pane orientation
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: fine cursor-position LSP requests

- [x] Track cursor position from TextEdit output and compute line/column accurately
- [x] Trigger hover/completion LSP requests on demand (Ctrl+Hover / Ctrl+Space)
- [x] Add tests for position conversion in Buffer
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: Debug Adapter Protocol (DAP) stub

- [x] Add DebugAdapter struct in new ocelot_debug crate or existing crate
- [x] Implement DAP message framing (Content-Length headers) and basic launch/initialize
- [ ] Wire DAP start/stop to existing debug panel commands
- [x] Add tests for DAP message framing
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: wire DAP client into GUI debug panel

- [x] Add ocelot_debug dependency to ocelot_gui
- [x] Add debug_adapter field and start/stop helpers to OcelotApp
- [x] Update debug panel Start/Stop buttons to launch/terminate configured adapter
- [x] Add tests for debug panel state transitions
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: finishing touches (F5, status bar, completion insert)

- [x] Bind F5 to workbench.action.debug.start
- [x] Add status bar line/column display
- [x] Implement completion item insertion into active buffer
- [ ] Add tests where pure
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: multi-cursor editing

- [x] Design Cursor data structure (position + selection)
- [x] Add multi-cursor buffer edit API in ocelot_core
- [x] Implement add-cursor-up/down and column selection commands + keybindings
- [x] Implement edit-at-all-cursors (insert/delete/type)
- [x] Add tests for multi-cursor operations
- [ ] Run pre-commit gate and commit/push
- [ ] Implement real rendered syntax highlighting in editor

## Ocelot VS Code parity: rendered syntax highlighting

- [x] Survey current syntax highlighter and GUI layouter integration
- [x] Highlight visible text in the layouter using Highlighter spans
- [x] Add tests for color/spans mapping helpers
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: branch switcher in SCM

- [x] Inspect current SCM/git integration code
- [x] Add branch list fetch command and model
- [x] Render branch switcher in SCM panel with checkout action
- [x] Add tests for branch parsing helpers
- [ ] Run pre-commit gate and commit/push

## Ocelot VS Code parity: undo/redo stack

- [x] Add Undo/Redo actions to keymap
- [x] Wire undo/redo to buffer in active pane
- [x] Add tests for undo/redo helpers if pure
- [ ] Run pre-commit gate and commit/push
