# VSCode & Competitor Feature Research

This document serves as a feature parity checklist for the Ocelot editor, comparing industry leaders and Rust-based challengers.

## 🚀 Feature Matrix

| Feature | VSCode | Zed | Lapce | Fleet | Sublime Text | Priority |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Extension Host** | Separate Process | WASM/Native | WASM | Distributed | Python API | P0 |
| **LSP Support** | Native/Built-in | Native/Built-in | Native/Built-in | Native | Plugin-based | P0 |
| **GPU Rendering** | Electron (Chromium) | GPUI (Metal/Vulkan) | Druid/Floem | Custom | Custom (ST4) | P1 |
| **AI Assistant** | Copilot/Plugins | Built-in Agents | Limited | JetBrains AI | Plugin-based | P1 |
| **Remote Dev** | SSH/Containers | Collaboration | SSH/Native | Distributed | Limited | P1 |
| **Keybindings** | JSON/Customizable | JSON | JSON/Custom | JetBrains Sync | Package Ctrl | P2 |
| **Themes** | CSS/JSON | JSON | JSON | JetBrains UI | CSS/JSON | P2 |
| **Marketplace** | Centralized | emerging | emerging | JetBrains | Package Control | P1 |
| **Workspace Trust** | Strict Mode | Trust-based | Basic | Enterprise | N/A | P2 |

---

## 🔍 Detailed Component Analysis

### 1. Extension Host & LSP Handling
- **VSCode**: Uses a separate process for the extension host to prevent plugins from freezing the UI. Communicates via JSON-RPC.
- **Zed**: Leverages WASM for lightweight, secure extensions and native integration for core AI/LSP.
- **Lapce**: Focuses on WASM-based plugins to maintain high performance and memory safety.
- **Fleet**: Distributed architecture where the "backend" (indexing, LSP) can run on a remote server.
- **Sublime**: Python-based API; highly performant but lacks the strict process isolation of VSCode.

### 2. AI Integration
- **Zed**: Deeply integrated AI (inline transforms, chat, context-aware agents) treated as a first-class citizen.
- **VSCode**: Ecosystem-driven (Copilot), allowing various LLM providers via extensions.
- **Fleet**: Integrated JetBrains AI with deep project indexing.

### 3. Remote & Workspace Features
- **VSCode**: "Remote Development" pack (SSH, WSL, Dev Containers) allows the server to run on the target machine.
- **Zed**: Real-time collaborative coding (CRDTs) and remote pairing.
- **Lapce**: Native remote development support focusing on low-latency SSH.
- **Fleet**: Fully distributed; the editor is a thin client for a remote workspace.

### 4. Performance & Rendering
- **VSCode**: Electron-based; flexible but resource-heavy.
- **Zed**: Written in Rust with a custom GPU framework (GPUI).
- **Lapce**: Rust-based; uses GPU acceleration for lightning-fast UI.
- **Sublime**: Proprietary C++/Python; legendary for speed and low overhead.

---

## ✅ Planning Checklist for Ocelot
- [ ] **Core Architecture**: Implement a multi-process model (UI $\leftrightarrow$ Extension Host).
- [ ] **LSP Client**: Full Language Server Protocol implementation.
- [ ] **Plugin System**: Evaluate WASM vs. Native Rust plugins for safety/performance.
- [ ] **Rendering**: Select a Rust GPU crate (e.g., wgpu) for hardware acceleration.
- [ ] **AI Layer**: Define internal API for LLM integration (context windows, RAG).
- [ ] **Remote Layer**: SSH-based agent for remote file system and LSP execution.
- [ ] **Marketplace**: Define manifest format for extensions and theme sharing.
