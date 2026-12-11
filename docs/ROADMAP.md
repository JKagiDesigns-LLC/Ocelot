# Ocelot Roadmap

## App features in progress / planned

- Real remote/SFTP file system provider (currently HTTP + SFTP stub).
- Inline blame gutter per line.
- Commit graph / visual history lanes.
- Stash list, apply, and drop UI.
- Fuzzy file finder (`Ctrl+P` file mode).
- Multi-root workspace support.
- Editor ruler columns and indentation guides.
- Word wrap + soft tabs toggle.
- Auto-save and crash recovery.
- Search across workspace with ripgrep fallback.
- Tab previews and pinned tabs.
- Zen mode / full-screen editor.
- Custom color schemes editor.
- Vim macro recording.
- Bracket pair colorization.
- Semantic token highlighting.
- Type hierarchy / call hierarchy via LSP.
- Code lens / inline references count.
- Rename symbol across workspace.
- Native Wayland and Windows ARM builds.

## Marketplace extensions we want to ship

- **ocelot-vscode-keybindings** — import and sync VSCode keymaps.
- **ocelot-toml** — TOML language support (formatter, schema validation).
- **ocelot-markdown** — Markdown preview, outline, and path completions.
- **ocelot-gitlens-lite** — inline blame, hover commit details, history lens.
- **ocelot-rust-analyzer-bridge** — launcher and status integration for rust-analyzer.
- **ocelot-python-tools** — auto venv discovery, test runner, formatter wrappers.
- **ocelot-json-schema** — JSON schema validation and completions.
- **ocelot-deno-node** — Deno/Node runtime task integration.
- **ocelot-ai-local** — bundled local assistant provider (Llama.cpp/Ollama).
- **ocelot-telemetry-viewer** — query and visualize the local telemetry database.
- **ocelot-deploy** — one-click deploy pipeline templates.

See `todo.md` for the day-to-day task tracker.
