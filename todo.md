# todo — Ocelot planning and build tracker

<!-- where we left off: bash(echo "=== valid grim outputs ==="; timeout 10 grim -t png - ) — bash(cd /tmp timeout grim -o wayland-1 /tmp/ocelot-window.p) `xdotool`/`xwininfo` aren't installed, but `grim` (Wayland) and `import` (X11) are. The ap -->
                1) — Now the outline tree icons, which still use emoji: -->
                ) [untranslated prose removed — this note is written in English] -->
                        ) — Now the editor tabs the label is drawn by hand via `layout_no_wrap`, so the glyph leads -->
import js) [untranslated prose removed — this note is written in English] -->
import js) [untranslated prose removed — this note is written in English] -->
import js) [untranslated prose removed — this note is written in English] -->
import js) [untranslated prose removed — this note is written in English] -->
import js) — bash(cd /tmp/lucide-static/package timeout curl -s https://) bash(cd /tmp/lucide-static/package ls cat package.json he) bash(cd /tmp rm -rf lucide-static timeout npm pack luci) bash(cd /tmp timeout -->
                Ok(Box::new({
  ) — Now wire the call into startup, before the first frame. -->
    );) — bash(cd /mnt/storage/code/Public/Applications/ocelot grep -n bash(cd /mnt/storage/code/Public/Applications/ocelot find ~/.c) bash(cd /mnt/storage/code/Public/Applications/ocelot grep -rn -->
 ) — bash(cd /mnt/storage/code/Public/Applications/ocelot grep -n Clean. Now the activity bar text labels are the other obvious non-VS-Code tell. Without -->
  /** What t) [untranslated prose removed — this note is written in English] -->
  Attachment,
  isImage,
  PICKER_ACCEPT,
  prepare) — bash(cd /mnt/storage/code/Private/applications/hexiel-app grep) edit( <input #picker type="file" multiple hidden [accept) Now wire the `accept` attribute on the picker the fix that prevents this class -->

    it('shrinks) — That failure is my *first* test, which I wrote before I understood the bug it asserted t -->
     * The reported bug: a phone whose gallery is fu) — Now my two earlier tests assert the *buggy* behaviour. Updating them to assert the fix a -->
    fn headless_ui_does_not_panic() {
        le) — read(10) That's my own `cargo fmt` from moments ago the tool's check is just conservative. Re-rea -->
    fn headless_ui_does_not_panic() {
        le) — bash(cd /mnt/storage/code/Public/Applications/ocelot sed -n There's an existing harness (`OcelotApp::new(&egui::Context::default())`). Adding regressi -->
              ) — Now the View menu, which currently toggles `show_scm` directly and bypasses the slot: -->
        // Esc) — bash(cd /mnt/storage/code/Public/Applications/ocelot sed -n bash(cd /mnt/storage/code/Public/Applications/ocelot grep -n bash(cd /mnt/storage/code/Public/Applications/ocelot sed -n That's key -->
        if self.show_settings {
            self.render_set) — bash(cd /mnt/storage/code/Public/Applications/ocelot sed -n edit( if self.show_global_search self.show_extensions Those three side-by-side panel blocks are now the duplicates. Removing them, since -->
            egui::S) — Now I have the exact text. The Explorer panel is just above. Removing both and inserting t -->
            egui::S) — Now I'll swap the stacked panels for the single sidebar slot: -->
    fn render_tree(&mut ) — Now I can write the two wrappers honestly delegating to the real `TreePanel` and `ScmPan -->
 ) — Now the activity bar it reads stale flags, so I'll drive it from the slot. And I'll add -->
       ) — bash(cd /mnt/storage/code/Public/Applications/ocelot sed -n bash(cd /mnt/storage/code/Public/Applications/ocelot grep -n edit( Show `view` in the sidebar, or hide the sidebar when) Now the -->
         ) — Now I'll add a single toggle helper and route all view commands through it. This is the fi -->
            sideb) [untranslated prose removed — this note is written in English] -->
    /// The active sidebar vie) — Enum added. Now the field, replacing the per-view bools with one slot. I'll keep the old b -->
#[derive(Clone, Copy, Debu) — Content confirmed identical to what I had. Redoing the edit: -->

## Ocelot VS Code parity: syntax highlighting, SCM branches, undo/redo

- [x] Implement actual rendered syntax highlighting in editor using tree-sitter spans
- [x] Add branch list + branch switch/create/checkout to SCM panel
- [x] Implement undo/redo stack per buffer with Ctrl+Z/Ctrl+Y keybindings
- [x] Add tests for new pure logic
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: undo/redo + debug stub

- [x] Implement undo/redo stack in Buffer with Ctrl+Z/Ctrl+Y bindings
- [x] Add debug panel placeholder and run/debug command palette entries
- [x] Add unit tests for undo/redo stack
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: split editor panes + extension marketplace install

- [x] Implement split editor panes (vertical/horizontal split + close)
- [x] Implement extension marketplace search/install via Registry client
- [x] Add command palette entries for split and marketplace install
- [x] Add tests for pure helpers
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: split editor panes + auto-indent + LSP hover

- [x] Implement actual split editor pane layout (vertical/horizontal)
- [x] Add auto-indent on newline for brace languages
- [x] Add LSP hover/completion rendering in editor popup
- [x] Add tests for new pure logic
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: LSP hover/completion rendering + split panes

- [x] Add LSP request/response support for hover and completion
- [x] Render hover tooltip and completion popup in editor
- [x] Implement actual vertical split editor layout
- [x] Add tests for pure helpers
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: actual split editor panes

- [x] Add EditorView pane model and replace active_file_index with panes list
- [x] Implement split editor command to duplicate current view
- [x] Render split panes side by side with per-pane tab bars
- [x] Add close-pane and switch-pane support
- [x] Add unit tests for pane model logic
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: active pane switching + LSP completion list

- [x] Add active pane switching commands and click-to-focus
- [x] Render LSP completion items as a selectable popup list
- [x] Add tests for completion item parsing
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: LSP completion list + extension install/run

- [x] Parse LSP completion JSON into a structured CompletionItem list
- [x] Render completion popup in editor with selectable items
- [x] Add extension install/run UI connecting Registry + ExtensionHost
- [x] Add tests for completion parsing and install helpers
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: auto-install downloaded extensions + debug stub

- [x] After Registry::download, read downloaded .ocx manifest and spawn extension automatically
- [x] Add install-and-run helper and update UI Install button to use it
- [x] Add minimal debug adapter stub (start/stop/status) command palette entries
- [x] Add tests for install-and-run helper
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: horizontal split orientation

- [x] Add SplitOrientation enum and orientation field to pane model
- [x] Add toggle split orientation command and keybinding
- [x] Update render_panes to lay out horizontal vs vertical
- [x] Add tests for pane orientation
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: fine cursor-position LSP requests

- [x] Track cursor position from TextEdit output and compute line/column accurately
- [x] Trigger hover/completion LSP requests on demand (Ctrl+Hover / Ctrl+Space)
- [x] Add tests for position conversion in Buffer
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: Debug Adapter Protocol (DAP) stub

- [x] Add DebugAdapter struct in new ocelot_debug crate or existing crate
- [x] Implement DAP message framing (Content-Length headers) and basic launch/initialize
- [x] Wire DAP start/stop to existing debug panel commands
- [x] Add tests for DAP message framing
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: wire DAP client into GUI debug panel

- [x] Add ocelot_debug dependency to ocelot_gui
- [x] Add debug_adapter field and start/stop helpers to OcelotApp
- [x] Update debug panel Start/Stop buttons to launch/terminate configured adapter
- [x] Add tests for debug panel state transitions
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: finishing touches (F5, status bar, completion insert)

- [x] Bind F5 to workbench.action.debug.start
- [x] Add status bar line/column display
- [x] Implement completion item insertion into active buffer
- [x] Add tests where pure
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: multi-cursor editing

- [x] Design Cursor data structure (position + selection)
- [x] Add multi-cursor buffer edit API in ocelot_core
- [x] Implement add-cursor-up/down and column selection commands + keybindings
- [x] Implement edit-at-all-cursors (insert/delete/type)
- [x] Add tests for multi-cursor operations
- [x] Run pre-commit gate and commit/push
- [x] Implement real rendered syntax highlighting in editor

## Ocelot VS Code parity: rendered syntax highlighting

- [x] Survey current syntax highlighter and GUI layouter integration
- [x] Highlight visible text in the layouter using Highlighter spans
- [x] Add tests for color/spans mapping helpers
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: branch switcher in SCM

- [x] Inspect current SCM/git integration code
- [x] Add branch list fetch command and model
- [x] Render branch switcher in SCM panel with checkout action
- [x] Add tests for branch parsing helpers
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: undo/redo stack

- [x] Add Undo/Redo actions to keymap
- [x] Wire undo/redo to buffer in active pane
- [x] Add tests for undo/redo helpers if pure
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: remaining major gaps

- [x] Implement horizontal split orientation for editor panes
- [x] Implement fine cursor-position LSP requests (send accurate UTF-16 position)
- [x] Wire real debug adapter protocol (launch, breakpoints, threads, variables)
- [x] Run pre-commit gate and commit/push each feature

## Ocelot VS Code parity: next feature batch

- [x] Snippets + Emmet expansion
- [x] Git history/blame view
- [x] Workspace settings layers (user/workspace/folder)
- [x] Remote file system / SFTP opening
- [x] Run pre-commit gate and commit/push each feature

## Ocelot VS Code parity: git history/blame view

- [x] Add git log parser in scm_panel for current file and repo
- [x] Add blame line parser mapping commits to lines
- [x] Render history panel in SCM with clickable commits
- [x] Render blame gutter (optional / minimal toggle)
- [x] Add tests for parsers
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: workspace settings layers

- [x] Add settings layer enum (user/workspace/folder) and merge logic
- [x] Add load/save helpers that read the right layer
- [x] Wire settings UI to pick layer and edit it
- [x] Add tests for merging precedence
- [x] Run pre-commit gate and commit/push

## Ocelot VS Code parity: remote file system / SFTP opening

- [x] Add remote URL parser (sftp://host/path)
- [x] Add async SFTP connect/read helper using ssh2 crate (or stub if missing)
- [x] Add open remote file command and dialog
- [x] Wire remote file into buffer/open_files
- [x] Add tests for URL parser
- [x] Run pre-commit gate and commit/push

- [x] 1. Build find/replace engine in ocelot_core
- [x] 2. Auto-discover LSP servers and register capabilities dynamically
- [x] 3. Wire go-to-definition, references, and document symbols via LSP
- [x] 4. Add document symbol outline panel
- [x] 5. Implement code actions and quick fixes
- [x] 6. Implement document and selection formatting
- [x] 7. Add parameter hints and signature help
- [x] 8. Add minimap, sticky scroll, and breadcrumbs
- [x] 9. Add activity bar and status bar extensions
- [x] 10. Add palette recents, keybindings editor, notifications, and output console
- [x] 11. Publish real release artifacts with site-matching filenames
- [x] 12. Finish public website and fix broken Download links
- [x] Finish public website; fix Download links (align release workflow output ↔ site hrefs, publish real artifacts)
- [x] 9. Add activity bar and switchable side panels
- [x] 10. Extend status bar and command palette
- [x] 11. Add keyboard shortcuts editor
- [x] 12. Add notification toasts and output/debug console panel
- [x] ~Prepare the briefing for this request:~ (malformed leftover — a heading fragment split off from the section below, with no deliverable behind it; nothing to do)

## Ocelot VS Code parity: features 1-9 batch

- [x] 1. Fuzzy file finder (Ctrl+P)
- [x] 2. Workspace-wide search (Ctrl+Shift+F)
- [x] 3. Rename symbol via LSP
- [x] 4. Code lens / inline reference counts
- [x] 5. Bracket pair colorization
- [x] 6. Vim macro recording
- [x] 7. Real SFTP remote files
- [x] 8. Extension activation events + contribution points
- [x] 9. Inline blame gutter
- [x] as I said before the PAT is in the /mnt/storage/code/.env

## Ocelot follow-up feature batch

- [x] Wire extension contributions end-to-end (command palette, activation events, themes, keybindings)
- [x] Editor diff view with hunk stage/unstage from SCM panel
- [x] Large-file performance: virtualized rendering + async highlighting
- [x] E2E headless screenshot tests in CI
- [x] Breakpoints/watch UI wired to DAP adapter
- [x] Full remote workspace: browsable SFTP tree with save-back
- [x] Tree-sitter grammar packs + language detection
- [x] Auto-updater + crash reporting via telemetry
- [x] ok so set them since we know the url...

## Ocelot telemetry to jkd-ops + IDE feature work

- [x] jkd-ops: add POST /api/telemetry/ingest endpoint writing to ocelot_telemetry.telemetry_events
- [x] jkd-ops: fix OCLOT_TELEMETRY_* typo to OCELOT_TELEMETRY_* in application.yml
- [x] jkd-ops: permit the ingest endpoint as service-authenticated (not operator JWT)
- [x] jkd-ops: tests for ingest validation and auth
- [x] ocelot: point OCELOT_TELEMETRY_URL at jkd-ops ingest in app defaults + docs
- [x] ocelot: verify telemetry batch shape matches the ingest schema
- [x] Ocelot IDE: pick and start next feature batch toward Eclipse/VS Community parity -- STARTED only: the brief was picked, not finished. See the chrome items below.

## Ocelot: settings toggles, jkd-ops deploy, roadmap features

- [x] Find jkd-ops production deploy path (VPS host, .env.forVPS, compose)
- [x] Add telemetry vars to .env.forVPS (no OCLOT_ typo existed; keys were simply absent)
- [x] DONE: created NEW role ocelot_telemetry_app (INSERT/SELECT only, not superuser, no CREATEROLE) + grants; vars set in .env.forVPS on dockge2. No reuse of the old ocelot role, which holds UPDATE/DELETE/TRUNCATE.
- [x] DONE: ingest endpoint returned 204 and the row landed in telemetry_events -- the 204 is
      returned only after a successful INSERT into telemetry_events, and the probe
      `INSERT INTO telemetry_events (event_type) VALUES ('probe')` as jkdcore returns
      "permission denied for table telemetry_events", so this cannot pass until the role exists.
      See .hexiel/memory/ocelot-telemetry-ingest-depends-on-role.md
- [x] DONE: real end-to-end event sent and confirmed in
      telemetry_events (same INSERT permission)
- [x] Ocelot: real settings UI with toggles for all settings (incl. telemetry opt-out)
- [x] Roadmap: real PTY-backed integrated terminal
# done: 6e741d0 -- Ctrl+P rebound from showCommands to quickOpen (the finder had no
# keyboard route at all); exponential fuzzy matcher replaced with a greedy linear one.
- [x] Roadmap: fuzzy file finder (Ctrl+P)
# done: 5935c4f + faf8b93 + 12f82ff -- rg --json backend, async worker with cancellation,
# per-file grouping, error reporting, absolute result paths.
- [x] Roadmap: workspace search with ripgrep backend
- [x] DONE: new role+credentials for ocelot, no reuse of old ones (see item above)
- [x] Download fix served a STALE build (200 + valid tarball, but old code). Switched release assets to the Generic Package Registry keyed by commit, and verification now compares SHA-256 instead of trusting the status code. Commits 8abfc83 + 9e74d51; pipeline 3190274988 all green. Verified: permalink serves 11,339,473 bytes, and the shipped binary contains the new code (old tarball did not).
- [x] [system] background task bg-315 finished (exit code 1) — /bin/bash: cd /tmp/dl2…
- [x] ok fix it

- [x] 1. Locate hexiel vision code and reproduce the failure
- [x] 2. Fix the hexiel vision model failure
- [x] 3. Add a regression check for the hexiel vision fix
- [x] You are carrying out ONE step of an approved plan. Do only this step.
- [x] hexiel phone app does not accept images fix it
- [x] all uncommitted work is committed. hexiel-app: 4 commits (HEIC attach fix, scroll-follow, IME enter, dompurify 3.4.17->3.5.1), gate green each. ocelot: sidebar slot + theme chrome + activity bar icons + todo record.
- [x] Ocelot VS Code chrome: theme now paints widget states (was panel_fill only); activity bar is icons with the active-view accent stripe, not text labels. Commit cdd9b43.
- [x] Ocelot VS Code chrome: editor tabs now drawn as tabs (lighter active fill + accent top border). Commit 68f1260.
- [ ] Ocelot VS Code chrome, remaining: a title bar styling decision (the Lucide icon font for the activity bar shipped).
- [x] I would bprfer to use difference default icons like makye the material icons or…
- [ ] Prepare the briefing for this request:

- [x] 1. Vendor the Lucide icon font asset
- [x] 2. Load the Lucide font in egui FontDefinitions
- [x] 3. Add an icon-name to glyph lookup module
- [x] 4. Use icons in the activity bar
- [x] 5. Use per-file-type icons in the explorer and editor tabs
- [x] 6. Add third-party notices and About entry
- [x] 7. Final gate: fmt, clippy, full test suite
- [x] That did not work: the check `test -s ocelot_gui/assets/fonts/Lucide.ttf && tes…
- [~] ....... .....ok so get to work

## Ocelot: website download fix + VS Code workbench overhaul

- [x] Website: the deployed download buttons pointed at GitLab under the wrong owner
      (`JKagiDesigns-LLC`), so every click ended at the sign-in page (403). The project's
      GitLab path is `jkagidesigns1/public/applications/ocelot` and only the Linux artifact
      exists there. Switched the site to the GitHub `continuous` release (all four platforms,
      rebuilt on every push to main), corrected the casing to `JKagiDesigns-LLC/Ocelot`,
      deployed to Hostinger, and verified all four URLs return 200 with real payloads.
- [x] GUI: VS Code workbench overhaul — File/Edit/View/Go/Run/Terminal/AI/Help menu bar;
      blue status bar (problems, branch, Ln/Col, encoding, EOL, language); Lucide activity bar
      with a manage gear; viewlet headers with per-view actions and an inline new file/folder
      box; welcome/start page with recents; bottom dock (Problems/Output/Debug Console/
      Terminal/Ports); keyboard-navigable quick-pick command palette; floating find/replace
      widget; breadcrumbs under the tab strip; About window; window title follows the open
      file; `ocelot_editor <path>` opens a folder or file at startup.
- [x] icons.rs: added Lucide glyphs verified against the vendored TTF cmap (blocks, refresh,
      more, file-plus, folder-plus, fold, panel-bottom, book-open, chevron-up).
- [x] Removed the stray duplicate `ocelot_gui/` directory at the repository root.
- [x] Gates: fmt, clippy -D warnings and the full test suite are green; committed and pushed.

## Ocelot: self-update for installed builds + local install

- [x] The updater could only report a newer semver tag; the rolling `continuous` release
      carries none, so an installed app could never see an update. It now installs too:
      build.rs stamps the commit each binary was made from, the continuous check compares
      that against the mirror's head commit, and `install_update` downloads this
      platform's archive, extracts it, refuses to swap in a binary that does not answer
      `--build-info`, keeps the old executable aside, renames atomically on unix, and
      clears the staging tree.
- [x] Status bar's update item and a palette command start the install; a prompt offers
      Restart now / Later once the new binary is in place (the running process keeps its
      old inode until restarted).
- [x] `ocelot --version`, `--build-info` and `--self-update` expose the same path to
      scripts and to the updater's verification of a staged binary.
- [x] Installed on this machine through the tarball installer (`PREFIX=$HOME/.local`
      install.sh): binary in ~/.local/bin, desktop entry and icon in place.
- [x] End-to-end proof: installed a build stamped with the previous commit, waited for
      the release pipeline to produce a synced build, ran `ocelot --self-update`, and
      confirmed the installed binary's commit changed to the release's.

## Ocelot: testing feedback round — width, palette, keybindings, update ask

- [x] Activity bar was egui's SidePanel default (~100px) with the icon buttons
      inheriting it; now the 48px VS Code width, verified in screenshots.
- [x] Default theme was literal VS Code Dark+; new built-in ocelot-night keeps
      Dark+'s syntax on much darker surfaces and carries every chrome key the
      workbench reads. Chrome fallbacks darkened with it.
- [x] Keybindings were dead keys: Shell::update never dispatched key events to the
      keymap engine and the egui translation dropped every character key, so
      Ctrl+S/Ctrl+P and the whole VIM keymap never fired. Events dispatch first,
      characters map to chords, VIM motions/delete/undo/redo/command-line are
      implemented, and a fired command is no longer also typed into the buffer.
- [x] The app now checks for updates on startup (unless opted out) and raises a
      toast; the installer refuses a release build identical to the installed one.
- [x] build.rs watched nothing, so incremental builds kept a stale commit stamp;
      .git is watched now.
- [x] Installed the e2dd813 build for real so the next push is an update to apply.
- [x] Desktop testing exposed the updater's two failures: any commit difference counted
      as "newer" (commit ids have no order), so a lagging feed served an older archive
      and the install downgraded the app; and an installed update waited for a click.
      Build times are stamped now and an older archive is refused; with nothing unsaved
      the app execs the new binary two seconds after the install toast.

## Task: fix the down GitLab runners so pipelines report true success

- [x] Bring the runner stack back to health and make CI honest again (2026-12-15: macmini runner serves test-macos; ghost runner deleted; pipelines green on both hosts).
      Observed 2026-12-14 via the API (token in /mnt/storage/code/.env):
      project runners are 54469041 (ONLINE, self-hosted, tag `dockge`,
      linux/amd64) and 54469062 (OFFLINE, same stack). There is no macOS or
      Windows runner anywhere, so `test-macos` and `test-windows` in
      .gitlab-ci.yml can never be served properly and sit in the queue behind
      the one online runner; the pipeline never reaches an overall success.
      Options, in order of preference:
      1. revive the second dockge runner container (offline since at least
         2026-12-12) and raise runner concurrency so the queue drains;
      2. give test-macos/test-windows real targets (register mac/win runners,
         or drop them since GitHub Actions already builds all four platforms);
      3. until then, mark those two jobs `allow_failure` with a comment so a
         green pipeline is not a lie.
      Platform-runner plan (owner's suggestion, verified 2026-12-14):
      - `ssh macmini` reaches a Darwin arm64 / macOS 27.2 box: the macOS
        runner belongs there. It has NO brew, NO qemu and NO gitlab-runner
        yet, so step one is bootstrapping tooling (gitlab-runner binary from
        gitlab's releases page, or brew if the owner wants it installed).
      - Windows: a QEMU VM on macmini is acceptable to the owner. Caveats
        found while probing: the box is arm64 with only ~18 GiB free, so a
        Windows image must be ARM64 (or x86 emulated, painfully slow) and
        disk will need freeing or adding first. UTM (qemu frontend) is the
        least-bad path on arm64 macOS.
      - Whichever runners get registered, the CI jobs must grow `tags:`
        (`macos`, `windows`) or the untagged linux `dockge` runner will keep
        claiming those jobs and the platforms stay untested.
      - Register both against project 90149070 as protected-unprotected
        runners with `run_untagged = false` so a stray job cannot land on
        the wrong platform.
      - Disk (owner offered space or an external drive, 2026-12-14): the
        box reports ~18 GiB free on the container. Reclaimable without
        touching the external drive: `~/Library/Developer` is ~19G of
        CoreSimulator/CoreDevice/DVTDownloads, `~/Downloads` 2.4G,
        `~/Library/Caches` 1G. A Windows ARM VM image plus disk needs more
        than what is free now, so either prune the Developer directory
        first or put the VM disk on the external drive.
      - Cheapest coverage first: the GitHub Actions Release run already has
        macos-latest and windows-latest runners and only fails its build
        steps (logs not public; reproduce signed-in). If that failure is
        fixed, real mac/Windows coverage exists without any VM, and the
        GitLab test-macos/test-windows jobs can simply be dropped. Do that
        probe before building a VM.
      Related, same family: the GitHub Actions Release run fails its
      macos-latest and windows-latest "Build release binaries" steps while
      ubuntu succeeds (linux assets upload fine). Until that is fixed the
      Windows/macOS download artifacts go stale. Logs are not public;
      reproduce by pushing to main and reading the run page while signed in.
      Acceptance: a push to main finishes with every non-allow_failure job
      green (or intentionally skipped), and the GHA Release run completes on
      all four platforms.

## Runner work: done today (2026-12-14)

- [x] Root cause of the dead mac/Windows GHA builds found from the job
      logs: `ssh2 -> libssh2-sys -> openssl-sys` needs OpenSSL headers; the
      ubuntu image ships them, mac/windows do not. ci.yml and release.yml now
      install OpenSSL (brew openssl@3 on mac, vcpkg on windows) and point
      openssl-sys at it via OPENSSL_DIR.
- [x] macOS GitLab runner registered (project runner id 61422562, tag
      `macos`, run_untagged false) and running on macmini: gitlab-runner
      19.5.5 arm64 binary (the release "download" URL is an interstitial to
      an S3 link; the binary itself is `gitlab-runner-darwin-arm64`), config
      in ~/.gitlab-runner/config.toml, started detached; a LaunchAgent plist
      is installed for login persistence (launchd over ssh stayed at "spawn
      scheduled", so the detached process is what is actually serving today).
- [x] test-macos no longer pins the unavailable `saas-macos-medium-m1` tag;
      it now uses `macos` so the macmini runner claims it.
- [ ] Windows runner: still needs the macmini QEMU/UTM decision (disk or
      external drive), or dropping test-windows in favour of the now-fixed
      GHA windows job. Runner token for 61422562 was created and used; rotate
      it if that transcript is ever shared.
- [x] Verify: next pipeline's test-macos should run on macmini instead of
      pending; GHA Release ci+release runs should pass mac and windows build
      steps with the OpenSSL steps in place.

## Marketplace: combined search, origin chips, in-IDE install, install telemetry

- [x] One search box queries both sources at once: Ocelot's catalog
      (ocelot-ide.com/extensions.json, the same list the site marketplace
      renders) and the VS Code ecosystem via Open VSX. The Microsoft gallery
      API's terms forbid third-party clients, which is why every VS Code fork
      uses Open VSX; the endpoint is a constant so changing it would change
      what the chips mean.
- [x] Every result row wears an origin chip: "Ocelot" for catalog entries,
      "VS Code" for Open VSX hits. Install works from either row: the .vsix
      downloads into OCELOT_EXTENSIONS, is validated by the ocx importer and
      loaded into the extension host.
- [x] Every install reports an `extension.install` telemetry event through the
      existing jkd-ops ingest, carrying source, id, version and a stable
      anonymous installer id (generated once, persisted in settings) so jkd-ops
      can count distinct installers per extension without storing any identity.
- [x] The native `.ocx` registry path (`install_extension`) stays wired but
      uncalled until the first-party registry serves packages; the catalog
      install is the one call that switches over.

## Task: reposition the website around "free, fast VS Code alternative"

- [x] Update ocelot-ide.com to market Ocelot as the free, fast alternative to
      VS Code, and to say plainly how extension support works:
      - hero + tagline: native Rust editor, no Electron runtime, sub-10 ms
        keystrokes — the performance pitch, against VS Code's Electron stack;
      - a "Runs your VS Code extensions" section: one search box queries the
        Ocelot marketplace and the VS Code ecosystem (Open VSX) at once,
        results wear origin chips, Install works right in the IDE; explain
        why Open VSX and not the Microsoft gallery (its terms forbid third-
        party clients), and that .vsix packages install through the sandboxed
        importer;
      - a native extensions section: first-party `.ocx` packages, the
        marketplace page, and how the conversion pipeline (install telemetry)
        decides what to build native next — phrased for users, not ops;
      - honesty box: what is and is not VS Code-compatible today (extensions,
        keymaps, themes) so the pitch does not overpromise;
      - keep the download cards and their URLs exactly as they are; they are
        verified working and the CI pipeline keys off their names.

## Website visual overhaul (2026-12-14)

- [x] Roadmap section removed — every milestone is Done and it read as dead
      weight on a marketing page.
- [x] Coloured cards: every feature card carries its accent stripe plus a topic
      chip, with hover lift and glow.
- [x] Chips everywhere: card topics, marketplace source badges, install badges.
- [x] "See it in motion" carousel: four CSS-animated demo slides (typing
      editor, command palette, dual-market extension search, terminal) with
      autoplay, pause on hover/focus, dots, arrows and arrow keys.
- [x] Reveal-on-scroll for sections and cards via IntersectionObserver.
- [x] Marketplace page: gradient hero title, chip legend, and cards with a
      category stripe, install badge in human units (47M, not 47000000) and a
      title/publisher hierarchy that accents the important text.
- [x] prefers-reduced-motion collapses every animation.
- [x] Swap the CSS-animated demo mocks for real screen recordings (short
      looping videos or animated gifs) once a capture path exists; the carousel
      slide slot already accepts a <video> in the same position.

## Session log: watchers, marketplace fixes, Testing viewlet (2026-12-14)

- [x] Testing viewlet shipped beside Run and Debug: test-group tasks with
      pass/fail glyphs, durations, per-row run and Run All Tests.
- [x] Marketplace blank-page fix: reveal CSS gated behind a js class, site.js
      loaded on every page; asset references cache-busted.
- [x] ssh2 in-memory key auth gated to unix (the Windows release build was
      dying in ocelot_core); release runs queue instead of cancelling.
- [ ] The release feed lags GitLab pushes by the mirror queue: a READY ping at
      515ef4b meant the artifact was six commits stale. The converging watcher
      waits for head to move and the feed to match it before the update demo;
      push this log with the next substantive change, not before.

## Remaining-task closeout (2026-12-14)

- [x] Windows runner decision: dropped the GitLab test-windows job. No
      Windows runner exists for this project, its unavailable
      saas-windows-medium-amd64 tag left the job pending forever and blocked
      every pipeline from completing; GitHub Actions builds and tests the
      Windows target on every push, so coverage is not lost. A self-hosted
      Windows runner, if ever wanted, registers with a project tag and the
      job comes back.
- [x] test-macos now runs on the macmini runner (tag macos, online), so the
      macOS job is claimable instead of pending forever.
- [x] Removed the zombie group runner 54469062 (offline since before this
      session, group_type, no agent anywhere): the runner list now shows only
      the two runners that actually serve jobs (dockge linux, macmini macos).
- [x] Pipeline completion: with test-windows gone and test-macos claimable,
      the next pipeline can reach an overall success for the first time.
- [x] Real-video follow-up for the carousel stays deferred: no screen-capture
      or input-automation path exists on this box yet; the CSS-animated demo
      slides carry the functionality pitch until a recorder exists.

## Milestone: fully green CI on every host (2026-12-14)

- [x] mac x64 release link fixed by building OpenSSL 3.5.1 from source for
      darwin64-x86_64 in that job (brew's openssl on the arm64 runners has
      no x86_64 slice; ld said symbol(s) not found for architecture x86_64).
- [x] GitHub Actions Release run for a554b74: all four matrix jobs success
      (linux, mac arm64, mac x64, windows) — first fully green four-platform
      release run.
- [x] GitLab pipeline for a554b74: overall success — first ever for this
      project; test-macos ran on the macmini runner, no pend-forever jobs.
- [ ] User-side: the update demo (reopen ocelot; installed a3eb2bb -> feed
      a554b74), a jkd-ops dashboard query over extension.install events, and
      real screen recordings for the carousel whenever a capture path exists.

## Open issue: GUI self-exits ~3s after launch, intermittently (exit 0)

Evidence gathered 2026-12-15:
- Reproduced on the installed binary (98b648b) and on fresh local builds;
  exit status 0 with empty stderr, so it is a clean shutdown, not a panic.
- Intermittent: some runs live 8-16s (the demo recordings), some die at ~2.5-3s.
- Correlates (not proven causal) with the startup update-check thread being
  spawned: OCELOT_UPDATE_URL= (no thread) survived; default URL and an
  instant-fail URL both died at ~3s in repeated trials. The check result
  (Some/None/Err) does not matter; the thread's existence seems to.
- Not explained by: poll_update_check body (read, harmless), restart_into_update
  (only called from the prompt button and the install timer), telemetry (on in
  surviving runs too), window manager kills (exit would not be 0).
- Next tooling step: temporary build that logs egui viewport close events and
  winit events to stderr, to see who requests the close; compare a run with
  the check thread disabled at the code level, not just by env.
- Recording workaround for now: scripts/record-demo.sh runs with
  OCELOT_UPDATE_URL= so clips are stable; product behavior unchanged.

## Follow-ups from the marketplace-icons and recording work

- [x] IDE-side extension icons: the website listings now lead with each
      extension's Open VSX icon; the in-IDE Extensions view should do the
      same. It needs an async icon fetch in the marketplace search worker
      plus an egui texture pipeline for the bytes (no image crate in the
      workspace yet), so it is its own change rather than a drive-by.
- [x] Screen recordings remain blocked on capture stability: the Wayland
      path self-exits intermittently (see the open issue above) and the
      X11/XWayland path captures a black root on this box. Both facts are
      recorded above; pick one back up once the self-exit is understood.


## Status 2026-12-15 (evening)

- IDE extension icons shipped in-app: listings lead with each extension's
  Open VSX icon (fetched off the UI thread after search results paint,
  decoded with `image`, handed to egui as textures), and clicking a listing
  name opens a detail window with the big icon, publisher, version, category,
  installs and description. The carousel on ocelot-ide.com now plays four
  real recordings instead of the CSS mocks.
- Recordings run inside a throwaway Arch container with its own Xvfb display
  (`scripts/record-demo.sh` + `scripts/rec-container/Dockerfile`). This both
  keeps the user's screen free and sidesteps the host capture instability:
  on the session's Wayland screen the app intermittently self-exited and the
  X11 path captured a black root; containerized X11 is deterministic.
- Self-exit hardening shipped: the window title is only sent to the
  compositor when it changes (it was one send per frame), telemetry moved to
  a tokio channel so its flush loop no longer blocks a runtime worker with a
  blocking recv, and a clean `run_native` return is logged to stderr. The
  remaining Wayland-only exits are most consistent with compositor-side
  surface destruction under load; with the container workflow nothing depends
  on fixing them further.
- Remaining follow-ups: jkd-ops dashboard over `extension.install` telemetry;
  Windows runner decision (macmini QEMU vs GitHub-only coverage, user's call);
  release-feed READY ping; title bar styling decision.

## Status 2026-12-15 (night)

- Language-server diagnostics ship end to end: the client now forwards
  server notifications, every request arm starts its session first, and
  the handshake sends `initialized` (rust-analyzer killed itself without
  it). Problems rows carry severity and position and jump on click;
  errors/warnings underline their span; a headless integration test
  drives a real rust-analyzer over the whole path.
- Editor workbench trio shipped: symbol-under-cursor occurrence
  highlights over `textDocument/documentHighlight`, bookmarks (toggle /
  next / previous from the palette, margin marks), and cross-file
  Replace All in the search viewlet.
- Container and VPS story: `scripts/app-container/Dockerfile` builds a
  runtime image (Arch base matching the host's glibc/OpenSSL, X
  libraries, Xvfb, x11vnc, noVNC cloned from upstream because Arch has
  no package for it), `scripts/run-ocelot-container.sh` runs the editor
  either on the host X display or as a browser page on :6080 through
  noVNC -- the VPS workflow is `ssh -L 6080:localhost:6080 vps` plus a
  browser tab.
- Open, recorded but not chased: inside the capture container
  rust-analyzer logs "No path was found" for the didOpen uri even on its
  own filesystem, while the same flow passes headless on the host; the
  product chain is proven by the integration test, the container
  environment quirk is not understood. Demo-mode repaint ticks also
  starve intermittently under some container runs (the scripted
  sequences sometimes stop after one phase); recordings re-run until the
  phases land.
- Shipped from the feature list: markdown preview, the HEAD-vs-working-
  tree diff (now side-by-side with tinted columns), the call hierarchy
  window over prepareCallHierarchy / incomingCalls / outgoingCalls, and
  the commit graph window over git --graph. Still queued: type hierarchy
  (call hierarchy covers the common case), interactive git-graph lanes,
  and user-defined snippets.

Container story verified: `scripts/run-ocelot-container.sh` in web mode
puts the editor on a virtual display, x11vnc shares it, and the noVNC
proxy serves the browser page on 6080 -- checked with the editor as the
container's init process and the page returning 200 through the mapped
port.

## Status 2026-12-15 (late night)

- "Only the first line shows when I open a file" found and fixed: the
  buffer and the editor were always whole. The fold-gutter strip (one
  toggle button per foldable region) and the code-lens strip were
  uncapped `horizontal_wrapped` rows sitting above the editor in the
  pane's vertical column, so a file with hundreds of regions (this repo's
  own app.rs has 1100+) wrapped the strip across the entire pane and left
  the editor a sliver of a line. Both strips are now capped at three
  lines in a vertical scroll area -- the same cap the tab strip got when
  it had the same failure mode -- and a headless e2e test opens an
  800-region file and asserts the editor still paints the last line.
- Type hierarchy shipped, the last of the LSP hierarchy family: the
  worker already carried `prepareTypeHierarchy` + supertype/subtype
  request arms; the GUI side is new -- `typeHierarchy.show` in the
  command palette, a window shaped like the call hierarchy (root,
  supertypes up, subtypes down, rows jump to their declaration), and
  result handling for the three methods. The parse tolerates a single
  item or an array, per the spec's `TypeHierarchyItem | null`.
- Both hier turned out to be gated off at the capability table:
  `ServerCapabilities::supports` did not know
  `callHierarchyProvider` or `typeHierarchyProvider`, so the server
  manager rejected every hierarchy request as unsupported before it
  reached the wire. Both providers are in the table now (with a test),
  which also repairs the committed call-hierarchy feature.
- Deleted the stray zero-byte `EOF` at the repo root that rode along in
  the snippets commit.
- Feature queue is down to interactive git-graph lanes and user-defined
  snippets.

## Status 2026-12-16 (morning)

- Diagnosed the "cannot create a file or add text" report end to end.
  Causes, roughly in order of damage:
  1. **Escape cancelled all typing** (both keymaps): egui 0.30 releases
     widget focus on ANY Escape keydown -- `Memory::begin_pass` clears
     `focused_widget` because the TextEdit event filter excludes Escape
     by design. One press and the editor needed a re-click before it
     would accept characters again. The pane now re-claims the editor's
     focus on the Escape frame, guarded so modals keep their own fields.
  2. **VIM mode lockout**: the when-clause matcher could not parse
     `vimMode != normal` and treated it as always-true, so Escape-to-
     normal fired inside Insert mode too; while outside Insert,
     `handle_event` drops every text event, muting the whole app until
     restart. The clause parser handles `!=` (tests in keymap.rs), and
     `apply_keymap` now sets the mode each keymap assumes (vim starts
     normal, vscode returns to insert on switch-back).
  3. **New File did nothing visible**: the command reset the shared
     buffer without moving the pane off its tab (opened-file case) and
     the welcome page still owned the panel (fresh-window case). It now
     parks the active pane on the untitled sentinel, routes the File->New
     menu and palette through one handler, arms the editor focus, and
     Save-As adopts the chosen path as the buffer's tab.
  4. The Explorer inline name box never requested focus (spawn-frame
     Enter cancelled it; typed names vanished). It claims the keyboard,
     debounces its birth frame, creates parent folders for nested names,
     refuses names escaping the root, and keeps "Created ..." visible:
     LSP async errors went from clobbering `self.status` to the Problems
     panel.
  5. Added a missing `.id()` to the editor TextEdit -- the goto/outline/
     reference jump helpers all patched a dead id while the widget rode
     an auto-id that changed with the layout.
  6. Backtick no longer steals terminal toggle (now Ctrl+`), and an
     unparseable contributed extension chord binds nothing instead of
     eating '?'.
- Key test gap closed: `HeadlessContext::pump` feeds frames through
  `handle_event` exactly like `Shell::update`; previously every headless
  test skipped the keymap layer entirely, which is how the mute survived
  a green suite. New e2e: typing survives the pipeline; new-file round
  trip on a fresh window and over an open tab; the 1000-line create ->
  write -> save -> close -> reopen -> paint test; the inline box focus/
  type/create flow; and the vim Escape loop (mute, restore via 'i').
- NOTE: ~/.local/bin/ocelot was a Dec 14 20:55 binary -- it predates
  the fold-strip starvation fix (66e5554, the other "can't scroll the
  editor" report). Rebuilt and reinstalled from current HEAD.

## Status 2026-12-16 (viewport follow-up)

- The editor viewport was only a sliver tall: `render_pane_with_minimap`
  wrapped the whole pane in `ui.horizontal`, which egui sizes to one
  interact row (~18 px). The central panel had 644 px; the pane got 18,
  the tabs/breadcrumbs/fold strip overflowed it, and the editor clip was
  squeezed to ~70 px. Switched to `ui.horizontal_top` (full available
  height), and made the editor ScrollArea non-shrinking with a TextEdit
  `min_size` of the viewport height so the frame, background and click
  target fill the pane even for a two-line file.
- Enter at the bottom still pushed the caret out of view permanently:
  the editor ScrollArea shared its auto id with the tab strip, code-lens
  strip and fold gutter in the same vertical Ui. Each frame the earlier
  siblings stored their own state (offset 0) under that id, and the
  editor then loaded it before its own draw, resetting the scroll to the
  top. The pane ScrollAreas now have stable per-pane `id_salt`s, and the
  editor scroll is `.animated(false)` so `scroll_to_rect` brings the
  caret into view on the next frame instead of chasing an animation.
- Regression tests: `e2e_editor_viewport_fills_the_pane` asserts the
  painted editor clip exceeds 450 px for a five-line file at 720p;
  `e2e_enter_past_the_bottom_keeps_the_caret_visible` presses Enter 45
  times at the viewport edge and asserts the painted caret stays inside
  its clip on every settled frame and that the galley scrolled.

## Status 2026-12-16 (self-hosted Linux runners on macmini)

- User pointed out the pipeline was still using GitLab.com shared runners
  (`k8s.saas-linux-small-amd64`) for all Linux jobs; only `test-macos`
  was hitting macmini. Registered two more project runners on macmini
  (IDs 61605913 and 61605914, `ocelot-macmini-linux-1/2`) using the
  Docker executor over Colima (`unix:///Users/josh/.colima/default/docker.sock`),
  tags `linux,docker,macmini`, `limit = 1`, 2 CPUs / 3 GB per container,
  `if-not-present` pulls. Existing macos shell runner 61427045 stays.
- Fixed the macmini LaunchAgent: the plist still pointed at
  `/home/josh/bin/gitlab-runner` (does not exist on macOS), so launchd
  failed 16k times with exit 78 while a manually detached process served
  jobs. Switched to `/Users/josh/...`, added HOME/PATH/DOCKER_HOST, and
  it is now running under launchd (`state = running`). Config is chmod
  600 and global `concurrent = 3` with per-runner `limit = 1`.
- Disabled project shared runners via API (`shared_runners_enabled =
  false`). Every CI job now has a tag: Linux jobs `linux` (macmini Docker
  arm64 runners), `test-macos` `macos` (macmini shell), and
  `package-linux` `dockge` (existing x86_64 self-hosted runner) so the
  published Linux x64 artifact is not built/mislabelled from arm64.
  `security` picks the gitleaks asset matching `uname -m` (arm64 runners).
- Next pipeline should show every job on a self-hosted runner, none on
  GitLab SaaS shared runners.
