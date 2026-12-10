# Ocelot

![Ocelot Logo](assets/logo.png)

A fast, native code editor written in Rust.

Ocelot is a VSCode-compatible code editor built in Rust with a native GUI — no Electron runtime, no garbage collector. It features VSCode-compatible extensions, first-class language servers, and an AI-agnostic assistant.

## Features

- **Native Performance**: Rope-based text buffer and virtualized rendering for sub-10ms latency.
- **Real Language Support**: In-process LSP client for diagnostics, completion, and navigation.
- **Sandboxed Extensions**: Runs extensions in isolated child processes with a `vscode.*` API shim.
- **AI-Agnostic Assistant**: Bring your own provider: OpenAI, Anthropic, or local Ollama.
- **Built-in Themes**: 100+ CI-validated themes with live switching.
- **VIM & VSCode Keymaps**: Native VIM modal editing and VSCode-compatible keybindings.

## Getting Started

Visit [ocelot-ide.com](https://ocelot-ide.com) to download the latest preview build.

## License

PolyForm Noncommercial License 1.0.0.
