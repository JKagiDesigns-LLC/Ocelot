# Architecture Decision Record: Rust over Python for the Ocelot Editor

- **Status:** Accepted
- **Date:** 2026-12-10
- **Deciders:** Project maintainers (plan step 2 of 9)
- **Related:** `docs/planning/` (feature research, master roadmap)

## Context

Ocelot aims to be a VSCode-class code editor: multi-threaded UI, built-in
Language Server Protocol (LSP) support, an extension host capable of running
third-party extensions, a terminal emulator, and a slim runtime footprint.
Before any code is written we must pick the implementation language and the
GUI/stack approach, because every later roadmap item (extension compatibility
layer, marketplace format, CI hooks) depends on it.

Two candidates were considered: **Rust** and **Python**.

## Decision

We will build Ocelot in **Rust**, using:

1. **Rust core** — editor engine, text-buffer, extension host, LSP client,
   terminal emulation, and IPC are all written in Rust.
2. **Native GUI, no web runtime** — an egui/Slint-style immediate/declarative
   Rust GUI. We explicitly rule out Tauri (and Electron) because both would
   re-introduce the browser/webview runtime we are trying to shed; the goal is
   a single statically-linked binary with no bundled Chromium. (Tauri remains
   a fallback only if a cross-platform text-rendering milestone slips badly.)
3. **Built-in LSP client** — a first-party LSP client implemented in-process
   (JSON-RPC over stdio/socket) with one async task per server; no dependency
   on an external LSP proxy.
4. **VSCode extension compatibility layer** — a shim that provides the subset
   of the `vscode.*` API surface (commands, workspace, languages, windows,
   TextDocument content changes) plus a loader for `.vsix` packages, so that
   popular extensions can run with modest porting. Extensions execute in an
   isolated worker (seccomp/child-process sandbox) rather than in-process.
5. **Own marketplace format** — a first-party package manifest and registry
   format (signed `.ocx` archives with a manifest, semver, and provenance
   metadata), not the Open VSX/VSC marketplace protocol, though an importer
   will translate existing VSIX packages.

## Why Rust beats Python for this project

### 1. Performance

- The editor hot path — incremental text-buffer updates, syntax highlighting,
  tokenization on every keystroke, virtualized rendering of million-line
  files — must stay under a few milliseconds. Rust compiles to native code
  with zero-cost abstractions and no interpreter loop; Python's per-keystroke
  interpreter overhead and dynamic dispatch in inner loops would make large
  file editing visibly sluggish even with PyPy.
- Startup time: a statically linked Rust binary starts in tens of
  milliseconds. Python has interpreter boot + import cost that grows with the
  dependency graph of a large application.

### 2. Memory safety (without a GC)

- The editor runs an extension host, an LSP client, and a terminal emulator
  concurrently; data races and use-after-free here are crash- and
  security-relevant. Rust's ownership/borrow checker gives memory and thread
  safety at compile time with **no garbage collector pauses** — critical for a
  UI that must not stutter.
- Python is memory-safe via its GC and GIL, but the GIL is exactly what kills it
  for the next point.

### 3. LSP / extension-host concurrency

- LSP is inherently concurrent: one JSON-RPC connection per language server,
  each with partial-result streams, cancellation (`$/cancelRequest`), and
  progress notifications, multiplexed against a single UI thread. Rust's
  `async`/`Send + 'static`-checked futures let us run N language servers on a
  thread pool and prove that shared state cannot be mutated across tasks.
- The extension host must run many extensions, each possibly blocking, without
  stalling the editor. Rust threads + channels give real parallelism.
- Python's global interpreter lock serializes CPU-bound work: running three
  language servers plus an extension host in one interpreter process would
  negate the multi-core machine (this box has 14 CPUs; Python would leave most
  idle). Multiprocessing would mean pickling everything across process
  boundaries and a much heavier per-server interpreter footprint.
- VSCode itself isolates the extension host in a separate process for
  reliability and security; in Rust each server/extension worker is a cheap
  OS process/thread rather than a full Python interpreter (~30–80 MB each).

### 4. Slimmer runtime vs Electron (and vs Python)

- Electron bundles Chromium + Node (~150–200 MB installed, 100+ MB RSS idle).
  Ocelot's Rust core with an egui/Slint renderer targets a single 10–20 MB
  binary and idle memory in the tens of MB.
- Python would need an embedded interpreter plus hundreds of wheels (numpy-
  scale binary deps are irrelevant here, but GUI bindings like Qt/PySide are
  100+ MB), frozen with PyInstaller/Nuitka into a bundle comparable to
  Electron's — while still being slower at runtime.
- Distribution: one Rust static binary per platform vs a Python runtime +
  site-packages tree; cross-compilation with `cross`/cargo targets is routine.

### 5. Ecosystem fit

- First-class crates already exist for every subsystem: `ropey`/`xi-rope`
  style rope buffers, `tree-sitter` bindings (same parser VSCode-class editors
  use), `tokio` for LSP/IPC, `alacritty_terminal` for the terminal,
  `toml`/`serde` for config, `cargo audit`/`rustsec` for the security hook in
  step 5.
- Python's equivalent libraries are either bindings to C++ GUI toolkits (not
  a "own-GUI" approach) or missing (no maintained VSCode-grade extension
  sandbox story).

## Trade-offs accepted

| Concern | Mitigation |
| --- | --- |
| Slower iteration than Python | Hot-reload config/scripts; unit tests are fast with `cargo test`; scripting-level dynamism handled by the extension layer, not the core. |
| Smaller hiring pool than Python | Documented contribution guide (step 6); code kept idiomatic and modular so newcomers can work on one crate at a time. |
| GUI maturity of Rust toolkits | Choose egui/Slint for the core; keep the renderer behind an abstraction so the toolkit can be swapped without touching the editor engine. |
| Extension compatibility is incomplete by nature | Ship a documented compatibility matrix; prefer porting popular extensions over chasing 100% API coverage. |

## Consequences

- All nine plan steps target Rust tooling (`cargo`, `rustfmt`, `clippy`,
  `cargo audit`) in the pre-commit and CI hooks.
- The marketplace format (step 7) is designed around Rust-friendly
  signing/manifests (`.ocx`), with a VSIX importer for compatibility.
- No Python code ships in the product; Python may appear only in dev tooling
  (e.g. doc generators) if ever.
