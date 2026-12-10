# todo — Ocelot planning and build tracker

<!-- where we left off: bash(cargo fmt --all && cargo clippy --all-targets -- -D warnings) [untranslated prose removed — this note is written in English] -->
     ) — bash(cargo fmt --all cargo clippy --all-targets -D warnings) interrupted: I am now implementing Step **Implement sandboxed child-process extension host**. **Requirements**: Implement the `sandbox` -->
     Phase 2 themes: 100+ built-in themes in crates/ocelot_core/src/theme.rs and the
     Preferences menu in crates/ocelot_gui/src/app.rs now renders dynamically from
     theme_registry.ids() (sorted) instead of two hardcoded buttons. -->
<!-- hexiel: updated 2026-12-10 12:08 -->

- [x] Prepare the briefing for this request:
- [x] 1. Add first batch of ~32 built-in themes
- [x] 2. Add second batch of ~32 built-in themes
- [x] 3. Add final batch of ~33 built-in themes
- [x] 4. Make GUI theme menu dynamic
- [x] 5. Commit themes milestone
- [x] 6. Scaffold vscode.* extension API shim
- [x] 7. Implement .ocx archive importer
- [x] 8. Implement marketplace registry client
- [ ] 9. Implement sandboxed child-process extension host
- [x] 10. Wire Phase 3 together, update todo.md, final gate
- [ ] You are carrying out ONE step of an approved plan. Do only this step.
- [x] Add ureq dependency to ocelot_extension_host
- [x] Implement marketplace.rs (Registry, search/fetch_manifest/download, JSON parsing)
- [x] Update lib.rs doc comment
- [x] Run fmt, clippy, cargo test -p ocelot_extension_host
- [x] That did not work: the same python call was repeated 5 times without getting an…
- [~] That did not work: 6 tool calls in a row failed — the turn stopped here. State…
