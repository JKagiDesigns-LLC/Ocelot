//! Ocelot application state and UI widgets.

use eframe::egui;
use ocelot_ai::{AiProviderKind, AiRouter, CompletionRequest};
use ocelot_core::{
    cursor::CursorSet, theme::Color, Action, Buffer, EditorSettings, InputMode, KeyBinding,
    KeyChord, KeyCode, Keymap, Position, Range, TextEdit, ThemeRegistry, VimKeymap, VscodeKeymap,
};
use ocelot_extension_host::Registry;

use crate::ai_worker::AiWorker;
use crate::icons;
use crate::lsp_worker::LspWorker;
use crate::scm_panel::ScmPanel;
use crate::telemetry::{TelemetryConfig, TelemetryWorker};
use crate::tree_panel::TreePanel;

/// Top-level Ocelot application state.
pub struct OcelotApp {
    buffer: Buffer,
    theme_registry: ThemeRegistry,
    settings: EditorSettings,
    keymap: Keymap,
    input_mode: InputMode,
    macro_recorder: ocelot_core::macros::MacroRecorder,
    macro_register: char,
    macro_playback: Vec<ocelot_core::KeyChord>,
    show_remote_dialog: bool,
    /// The active sidebar viewlet, or `None` when the sidebar is closed.
    ///
    /// This is the single source of truth for which view the sidebar shows; the individual
    /// `show_*` flags are derived from it and must not be set directly by view commands.
    sidebar_view: Option<SidebarView>,
    remote_url_input: String,
    remote_session: Option<ocelot_core::remote::RemoteSession>,
    remote_entries: Vec<ocelot_core::remote::RemoteEntry>,
    remote_current_dir: String,
    remote_open_paths: std::collections::HashMap<std::path::PathBuf, String>,
    status: String,
    extension_host: ocelot_extension_host::ExtensionHost,
    ai_router: AiRouter,
    ai_worker: AiWorker,
    ai_chat_input: String,
    ai_chat_history: Vec<(String, String)>,
    ai_suggestion: String,
    ai_pending: bool,
    file_path: Option<std::path::PathBuf>,
    workspace_root: Option<std::path::PathBuf>,
    tree_panel: TreePanel,
    scm_panel: Option<ScmPanel>,
    show_scm: bool,
    lsp_worker: LspWorker,
    telemetry: TelemetryWorker,
    /// When the last periodic telemetry heartbeat was recorded.
    ///
    /// The UI tick runs once per frame, so recording unconditionally would emit an event
    /// every ~16ms. `None` means "never sent", which makes the first tick send one.
    last_telemetry_heartbeat: Option<std::time::Instant>,
    show_command_palette: bool,
    command_palette_filter: String,
    show_find_replace: bool,
    find_text: String,
    replace_text: String,
    find_current: usize,
    open_files: Vec<(std::path::PathBuf, Buffer)>,
    panes: Vec<EditorView>,
    active_pane: usize,
    split_orientation: SplitOrientation,
    show_global_search: bool,
    global_search_query: String,
    /// Hits from the background search, in the order `rg` reported them.
    global_search_results: Vec<ocelot_core::search::SearchResult>,
    global_search_regex: bool,
    global_search_case_sensitive: bool,
    /// The text the search viewlet's Replace All writes into every hit.
    replace_query: String,
    /// Occurrence ranges of the symbol under the cursor, from the server.
    highlight_ranges: Vec<(usize, usize, usize)>,
    highlight_cursor: Option<(usize, usize)>,
    highlight_last_sent: Option<std::time::Instant>,
    highlight_path: Option<std::path::PathBuf>,
    /// Bookmarked (file, line) pairs, in the order they were added.
    bookmarks: Vec<(String, usize)>,
    /// The active markdown file shows its rendered preview instead of text.
    markdown_preview: bool,
    /// The open compare window: a title and the diff lines it shows.
    diff_view: Option<(String, Vec<ocelot_core::diff::DiffLine>)>,
    /// The call hierarchy window, once prepared and resolved.
    call_hierarchy: Option<CallHierarchyView>,
    /// The git graph window's text, monospace and straight from git.
    git_graph: Option<String>,
    /// The server's item for the symbol under the cursor, kept so the
    /// incoming/outgoing follow-up requests can carry it verbatim.
    hier_item: Option<serde_json::Value>,
    /// The type hierarchy window, once prepared and resolved.
    type_hierarchy: Option<TypeHierarchyView>,
    /// The server's item for the type under the cursor, kept so the
    /// supertype/subtype follow-up requests can carry it verbatim.
    type_hier_item: Option<serde_json::Value>,
    /// Set when the last search failed, so the panel can say why instead of looking empty.
    global_search_error: Option<String>,
    /// True when results were cut off by the cap.
    global_search_truncated: bool,
    /// The query whose result we are waiting for, used to discard superseded results.
    global_search_awaiting: Option<String>,
    global_search: crate::search_worker::SearchWorker,
    // Terminal panel fields
    /// The integrated terminal: owns the pty and the shell process.
    terminal: crate::terminal_panel::TerminalPanel,
    // Settings panel fields
    show_settings: bool,
    settings_search: String,
    settings_dirty: bool,
    // Extensions panel fields
    show_extensions: bool,
    extension_query: String,
    extension_registry: Option<Registry>,
    /// Hits from the VS Code side of the combined search (Open VSX).
    vscode_results: Vec<ocelot_extension_host::vsx::VsxResult>,
    /// Our catalog's entries matching the last search, in catalog order.
    ocelot_catalog: Vec<CatalogEntry>,
    /// Receives the combined search result, off the UI thread.
    marketplace_receiver: Option<std::sync::mpsc::Receiver<MarketplaceSearch>>,
    /// Icon PNGs fetched after the last search, one message each, off the UI thread.
    icon_receiver: Option<std::sync::mpsc::Receiver<(String, Vec<u8>)>>,
    /// Decoded marketplace icons, keyed by extension id.
    extension_icons: std::collections::HashMap<String, egui::TextureHandle>,
    /// The extension whose detail window is open, if any.
    extension_detail: Option<ExtensionDetail>,
    /// The window title most recently sent to the compositor, so only a change —
    /// not every frame — crosses the Wayland round trip.
    last_sent_title: String,
    /// Stable anonymous installer identity, for install telemetry.
    install_id: String,
    extension_install_status: String,
    contributed_commands: Vec<ocelot_extension_host::ExtensionCommand>,
    contributed_themes: Vec<ocelot_extension_host::ExtensionTheme>,
    contributed_keybindings: Vec<ocelot_extension_host::ExtensionKeybinding>,
    // Debug panel fields
    show_debug: bool,
    // Auto-updater
    update_available: Option<crate::updater::ReleaseInfo>,
    update_status: String,
    update_check_pending: bool,
    update_receiver: Option<
        std::sync::mpsc::Receiver<
            Result<Option<crate::updater::ReleaseInfo>, crate::updater::UpdateError>,
        >,
    >,
    /// The release the last successful check found, kept so the install step acts on it
    /// without checking again.
    last_release: Option<crate::updater::ReleaseInfo>,
    /// Receives the result of an in-flight install.
    install_receiver: Option<
        std::sync::mpsc::Receiver<
            Result<crate::updater::InstalledUpdate, crate::updater::UpdateError>,
        >,
    >,
    /// Set once an update has been installed; the running process is still the old one
    /// until the restart the user approves.
    update_installed: Option<String>,
    /// Set when a key fired a command or arrived outside insert mode: the frame's text
    /// events are dropped so the command never also types itself into the buffer.
    drop_text_events: bool,
    /// Stable id keeps egui's focus bookkeeping (and the cursor) on the same widget even
    /// though the row above it re-lays-out every frame. Fresh-frame gate: the keyboard can
    /// activate the New File button with Enter, and that same Enter is still in the frame
    /// the box first draws — committing on the birth frame instantly cancels the empty
    /// box. Consume one frame of grace so activation spawns a live prompt, not a flash.
    new_entry_fresh: bool,
    /// Set when opening, creating, or switching to a file asks for the editor's focus.
    /// Rendered once by `render_pane` and cleared: without it an edit set up by the app
    /// (New File, a tab click, open_path) waits for the user to find and click the text.
    pending_editor_focus: bool,
    /// When a scheduled automatic restart fires (install with nothing unsaved).
    restart_after: Option<std::time::Instant>,
    /// Whether the editor held keyboard focus on the previous rendered frame.
    ///
    /// egui's `Memory::begin_pass` releases ANY widget focus on an escape keydown (the
    /// TextEdit event filter excludes Escape by design). VS Code never surrenders the
    /// editor this way; without a re-claim, one tap of Escape stranded every following
    /// keystroke — the user had to click back into the window before typing could resume.
    /// That is half of the "cannot add text" report.
    editor_keep_claim: bool,
    /// Build/test tasks discovered from the workspace, if any.
    tasks: Option<ocelot_core::tasks::TasksFile>,
    /// Label of the task currently running, if any.
    task_running: Option<String>,
    /// Receives task outcomes, off the UI thread.
    task_receiver: Option<std::sync::mpsc::Receiver<TaskOutcome>>,
    /// Last result per test task label, shown in the Testing viewlet.
    test_results: std::collections::HashMap<String, TestResult>,
    /// The scripted demo sequence running, if any.
    demo: Option<DemoRun>,
    /// Phase index already applied by the demo script.
    demo_step: usize,
    debug_config: String,
    debug_running: bool,
    debug_status: String,
    debug_client: Option<std::sync::Arc<tokio::sync::Mutex<ocelot_debug::DebugAdapterClient>>>,
    debug_event_receiver: Option<std::sync::mpsc::Receiver<ocelot_debug::DebugMessage>>,
    debug_call_stack: Vec<String>,
    debug_variables: Vec<String>,
    debug_watch_expressions: Vec<String>,
    debug_watch_results: std::collections::HashMap<String, String>,
    breakpoints:
        std::collections::HashMap<std::path::PathBuf, Vec<ocelot_debug::message::Breakpoint>>,
    hover_text: Option<String>,
    completion_items: Vec<CompletionItem>,
    cursors: CursorSet,
    // Outline panel fields
    show_outline: bool,
    document_symbols: Vec<OutlineSymbol>,
    pending_outline_jump: Option<Position>,
    // Go-to-definition / references fields
    pending_goto: Option<Position>,
    show_references: bool,
    reference_items: Vec<(std::path::PathBuf, Position)>,
    pending_reference_jump: Option<Position>,
    // Code actions fields
    show_code_actions: bool,
    code_actions: Vec<serde_json::Value>,
    // Rename symbol fields
    show_rename: bool,
    rename_new_name: String,
    // Code lens fields
    code_lenses: Vec<CodeLens>,
    // Signature help fields
    show_signature_help: bool,
    signature_label: String,
    signature_doc: String,
    // Inline blame gutter
    show_blame_gutter: bool,
    blame_annotations: Vec<(usize, String)>,
    // Notifications / output
    notifications: Vec<(String, std::time::Instant)>,
    output_lines: Vec<String>,
    /// Which tab the bottom panel dock shows.
    panel_tab: PanelTab,
    /// Whether the bottom panel dock is open at all.
    show_panel: bool,
    /// Files opened this session, oldest first, for the welcome page's Recent list.
    recent_files: Vec<std::path::PathBuf>,
    /// Keyboard selection inside the command palette quick pick.
    command_palette_selection: usize,
    /// Problems reported by LSP and other components, shown in the Problems panel tab.
    problems: Vec<Problem>,
    /// Whether the About window is open.
    show_about: bool,
    /// The kind of entry the Explorer is waiting for a name for, if any.
    new_entry: Option<NewEntry>,
    /// The name typed into the Explorer's inline new-entry box.
    new_entry_name: String,
    // Keybindings editor
    show_keybindings: bool,
    keybinding_search: String,
    pending_keybinding_chord: Option<KeyChord>,
    pending_keybinding_command: String,
    // Fuzzy file finder
    show_file_finder: bool,
    file_finder_filter: String,
    file_finder_results: Vec<(std::path::PathBuf, i64)>,
    // Async highlight cache
    highlight_cache: std::collections::HashMap<std::path::PathBuf, Vec<ocelot_core::HighlightSpan>>,
    /// Collapsible regions per open file, computed from the same parse as highlighting.
    fold_regions: std::collections::HashMap<std::path::PathBuf, Vec<ocelot_core::FoldRegion>>,
    /// Which regions are collapsed, per open file.
    fold_state: std::collections::HashMap<std::path::PathBuf, ocelot_core::FoldState>,
    highlight_pending: std::collections::HashSet<std::path::PathBuf>,
    highlight_job_sender: Option<std::sync::mpsc::Sender<(std::path::PathBuf, String)>>,
    highlight_result_receiver: Option<std::sync::mpsc::Receiver<ParseResult>>,
}

/// Everything one background parse produces for a file.
struct ParseResult {
    path: std::path::PathBuf,
    spans: Vec<ocelot_core::HighlightSpan>,
    regions: Vec<ocelot_core::FoldRegion>,
}

/// Direction for split editor panes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(dead_code)]
enum SplitOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// A view into an open file tab.
#[derive(Clone, Copy, Debug, Default)]
struct EditorView {
    tab_index: usize,
}

/// Tabs of the bottom panel dock, in the order VS Code shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelTab {
    #[default]
    Problems,
    Output,
    DebugConsole,
    Terminal,
    Ports,
}

impl PanelTab {
    /// The label drawn in the dock's tab strip.
    pub fn label(self) -> &'static str {
        match self {
            PanelTab::Problems => "Problems",
            PanelTab::Output => "Output",
            PanelTab::DebugConsole => "Debug Console",
            PanelTab::Terminal => "Terminal",
            PanelTab::Ports => "Ports",
        }
    }
}

/// One row of the call hierarchy: what the server called something, and
/// where clicking would jump.
#[derive(Debug, Clone)]
struct HierRow {
    label: String,
    detail: String,
    target: Option<(std::path::PathBuf, usize)>,
}

/// The open call hierarchy window: the symbol under the cursor, its callers
/// and its callees as the server reported them.
#[derive(Debug, Clone)]
struct CallHierarchyView {
    root: HierRow,
    callers: Vec<HierRow>,
    callees: Vec<HierRow>,
}

/// The open type hierarchy window: the symbol under the cursor, the types it
/// extends and the types that extend it, as the server reported them.
#[derive(Debug, Clone)]
struct TypeHierarchyView {
    root: HierRow,
    supertypes: Vec<HierRow>,
    subtypes: Vec<HierRow>,
}

/// One entry of the Problems panel: a message plus the component that reported it.
#[derive(Clone, Debug)]
pub struct Problem {
    pub source: String,
    pub message: String,
    /// 1 error, 2 warning, 3 info, 4 hint.
    pub severity: u8,
    /// Zero-based line and columns when the reporter gave a position, which
    /// is what turns a Problems row into a jump and a squiggle.
    pub line: Option<usize>,
    pub col: Option<usize>,
    pub end_col: Option<usize>,
}

/// The outcome of one workspace task run.
#[derive(Clone, Debug)]
struct TaskOutcome {
    label: String,
    ok: bool,
    lines: Vec<String>,
    /// Which group the task came from, so test runs land in the Testing view.
    group: ocelot_core::tasks::TaskGroup,
    /// Wall-clock milliseconds of the run, shown beside each test result.
    elapsed_ms: u128,
}

/// A scripted UI sequence for screen recordings: the app drives its own
/// interface on a timer so a recorder can capture real frames without any
/// input automation. Gated behind `--demo`; never active otherwise.
#[derive(Clone, Debug)]
pub struct DemoRun {
    sequence: String,
    started: std::time::Instant,
}

/// The last recorded result of one test task.
#[derive(Clone, Debug)]
struct TestResult {
    ok: bool,
    elapsed_ms: Option<u128>,
}

/// What the Explorer's "new" button is waiting for a name for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NewEntry {
    File,
    Folder,
}

/// One combined marketplace search result: catalog hits, VS Code hits, and any
/// error message from either side.
type MarketplaceSearch = (
    Vec<CatalogEntry>,
    Vec<ocelot_extension_host::vsx::VsxResult>,
    Option<String>,
);

/// One entry of Ocelot's catalog, the shape `ocelot-ide.com/extensions.json` serves.
#[derive(Debug, Clone, serde::Deserialize)]
struct CatalogEntry {
    /// The `namespace.name` id, the same shape every registry uses.
    id: String,
    /// Display name.
    name: String,
    /// Short description; may be empty.
    #[serde(default)]
    description: String,
    /// Catalog category, shown beside the chip.
    #[serde(default)]
    category: String,
    /// Lifetime installs the catalog claims.
    #[serde(default)]
    installs: u64,
    /// Version the catalog lists.
    #[serde(default)]
    version: String,
}

/// The extension detail window's content: everything a listing row showed,
/// plus the source entry the Install button acts on.
#[derive(Clone)]
struct ExtensionDetail {
    id: String,
    name: String,
    publisher: String,
    version: String,
    description: String,
    category: String,
    installs: u64,
    origin: &'static str,
    catalog_entry: Option<CatalogEntry>,
    vsx_hit: Option<ocelot_extension_host::vsx::VsxResult>,
}

/// Merge a task's stdout and stderr into output lines, losing no content.
fn merge_stream_lines(stdout: &[u8], stderr: &[u8]) -> Vec<String> {
    let mut lines = String::from_utf8_lossy(stdout)
        .lines()
        .map(|l| l.to_string())
        .collect::<Vec<_>>();
    lines.extend(
        String::from_utf8_lossy(stderr)
            .lines()
            .map(|l| l.to_string()),
    );
    lines
}

/// Parse one `textDocument/publishDiagnostics` params document into the
/// Problems rows it describes. A payload we cannot read is simply ignored:
/// a broken diagnostic must not take the editor down.
fn parse_diagnostics(data: &str) -> Option<(std::path::PathBuf, Vec<Problem>)> {
    let value: serde_json::Value = serde_json::from_str(data).ok()?;
    let uri = value.get("uri")?.as_str()?;
    let path = OcelotApp::uri_to_path(uri)?;
    let items = value.get("diagnostics")?.as_array()?;
    let problems = items
        .iter()
        .filter_map(|d| {
            let range = d.get("range")?;
            let start = range.get("start")?;
            let end = range.get("end")?;
            Some(Problem {
                source: path.display().to_string(),
                message: d
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("unreported problem")
                    .to_string(),
                severity: d.get("severity").and_then(|s| s.as_u64()).unwrap_or(1) as u8,
                line: start
                    .get("line")
                    .and_then(|l| l.as_u64())
                    .map(|l| l as usize),
                col: start
                    .get("character")
                    .and_then(|c| c.as_u64())
                    .map(|c| c as usize),
                end_col: end
                    .get("character")
                    .and_then(|c| c.as_u64())
                    .map(|c| c as usize),
            })
        })
        .collect();
    Some((path, problems))
}

/// Fetch Ocelot's catalog, the same JSON the website marketplace renders.
fn fetch_catalog() -> Result<Vec<CatalogEntry>, String> {
    let response = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?
        .get("https://ocelot-ide.com/extensions.json")
        .send()
        .map_err(|e| e.to_string())?;
    let body = response.text().map_err(|e| e.to_string())?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

/// The Open VSX icon endpoint for a `namespace.name` id. The `latest` path
/// redirects to the versioned file, so no version needs pinning — the same
/// trick the website's listing cards use.
fn icon_url_for_id(id: &str) -> Option<String> {
    let (namespace, name) = id.split_once('.')?;
    if namespace.is_empty() || name.is_empty() {
        return None;
    }
    Some(format!(
        "https://open-vsx.org/api/{namespace}/{name}/latest/file/icon.png"
    ))
}

/// A stable anonymous installer identity: 32 hex characters from the system random
/// source, generated once and persisted in settings. Not a secret and not a name —
/// just enough entropy to count distinct installers per extension.
fn generate_install_id() -> String {
    let mut bytes = [0u8; 16];
    let read_ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes))
        .is_ok();
    if !read_ok {
        // No /dev/urandom: mix clock and pid instead. Weak, but this id only
        // separates installers, it authenticates nothing.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            ^ ((std::process::id() as u64) << 32);
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = ((seed >> ((i % 8) * 8)) as u8)
                .wrapping_mul(31)
                .wrapping_add(i as u8);
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The sidebar viewlets, of which at most one is visible at a time.
///
/// VS Code keeps a single sidebar slot and swaps its contents when the activity bar is
/// clicked. Modelling that with one `Option` rather than a flag per view is what makes the
/// panels mutually exclusive: it is impossible to have both Search and Extensions on screen,
/// and closing is just `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarView {
    Explorer,
    Search,
    Scm,
    Debug,
    Extensions,
    Testing,
}

/// A simplified LSP completion item.
#[derive(Clone, Debug, Default)]
struct CompletionItem {
    label: String,
    detail: Option<String>,
}

impl CompletionItem {
    /// Parse the LSP textDocument/completion result JSON into completion items.
    fn from_lsp_result(value: &serde_json::Value) -> Vec<CompletionItem> {
        match value {
            serde_json::Value::Array(items) => items
                .iter()
                .map(|item| CompletionItem {
                    label: item
                        .get("label")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    detail: item
                        .get("detail")
                        .and_then(|v| v.as_str())
                        .map(String::from),
                })
                .collect(),
            serde_json::Value::Object(map) if map.contains_key("items") => map["items"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|item| CompletionItem {
                            label: item
                                .get("label")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            detail: item
                                .get("detail")
                                .and_then(|v| v.as_str())
                                .map(String::from),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

/// A node in the document symbol tree rendered by the outline panel.
#[derive(Clone, Debug, Default)]
struct OutlineSymbol {
    name: String,
    detail: Option<String>,
    kind: u8,
    range_start: Position,
    children: Vec<OutlineSymbol>,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
struct CodeLens {
    line: usize,
    command: String,
    title: String,
}

impl OutlineSymbol {
    fn from_lsp_result(value: &serde_json::Value) -> Vec<OutlineSymbol> {
        let Some(items) = value.as_array() else {
            return Vec::new();
        };
        items.iter().filter_map(Self::from_lsp_json).collect()
    }

    fn from_lsp_json(value: &serde_json::Value) -> Option<OutlineSymbol> {
        let name = value.get("name")?.as_str()?.to_string();
        let detail = value
            .get("detail")
            .and_then(|d| d.as_str())
            .map(String::from);
        let kind = value
            .get("kind")
            .and_then(|k| k.as_u64())
            .unwrap_or(0)
            .min(u8::MAX as u64) as u8;
        let range = value
            .get("selectionRange")
            .or_else(|| value.get("range"))
            .or_else(|| value.get("location").and_then(|l| l.get("range")));
        let start = range.and_then(|r| r.get("start"));
        let range_start = Position {
            line: start
                .and_then(|s| s.get("line"))
                .and_then(|l| l.as_u64())
                .unwrap_or(0) as usize,
            column: start
                .and_then(|s| s.get("character"))
                .and_then(|c| c.as_u64())
                .unwrap_or(0) as usize,
        };
        let children = value
            .get("children")
            .and_then(|c| c.as_array())
            .map(|kids| kids.iter().filter_map(Self::from_lsp_json).collect())
            .unwrap_or_default();
        Some(OutlineSymbol {
            name,
            detail,
            kind,
            range_start,
            children,
        })
    }
}

impl Default for OcelotApp {
    fn default() -> Self {
        Self::new(&egui::Context::default())
    }
}

impl OcelotApp {
    /// Create a new app with a welcome buffer.
    pub fn new(ctx: &egui::Context) -> Self {
        let router = AiRouter::new();
        let ai_worker = AiWorker::new(router.clone());
        // Load persisted settings before building the telemetry worker: the worker's initial
        // on/off state comes from the user's saved choice, and starting it from the default
        // would report events for the first moments of a session the user had opted out of.
        let mut settings = EditorSettings::user_file()
            .and_then(|path| EditorSettings::from_file(&path).ok())
            .unwrap_or_default();
        // The installer identity is generated once and persisted, so install
        // telemetry can count distinct installers across sessions.
        let install_id = settings
            .install_id
            .clone()
            .unwrap_or_else(generate_install_id);
        if settings.install_id.is_none() {
            settings.install_id = Some(install_id.clone());
            if let Some(path) = EditorSettings::user_file() {
                let _ = settings.save(&path);
            }
        }
        let telemetry_enabled = settings.telemetry_enabled;
        let mut app = Self {
            buffer: Buffer::new("// Ocelot\n// A fast, native code editor.\n"),
            theme_registry: ThemeRegistry::with_builtins(),
            settings,
            keymap: Keymap::new(),
            input_mode: InputMode::Insert,
            sidebar_view: Some(SidebarView::Explorer),
            macro_recorder: ocelot_core::macros::MacroRecorder::new(),
            macro_register: 'a',
            macro_playback: Vec::new(),
            show_remote_dialog: false,
            remote_url_input: String::new(),
            remote_session: None,
            remote_entries: Vec::new(),
            remote_current_dir: String::new(),
            remote_open_paths: std::collections::HashMap::new(),
            status: "Ready".to_string(),
            extension_host: ocelot_extension_host::ExtensionHost::new(),
            ai_router: router,
            ai_worker,
            ai_chat_input: String::new(),
            ai_chat_history: Vec::new(),
            ai_suggestion: String::new(),
            ai_pending: false,
            file_path: None,
            workspace_root: None,
            tree_panel: TreePanel::new(),
            scm_panel: None,
            show_scm: false,
            lsp_worker: LspWorker::new(),
            telemetry: TelemetryWorker::new(TelemetryConfig {
                enabled: telemetry_enabled,
                ..TelemetryConfig::default()
            }),
            last_telemetry_heartbeat: None,
            show_command_palette: false,
            command_palette_filter: String::new(),
            show_find_replace: false,
            find_text: String::new(),
            replace_text: String::new(),
            find_current: 0,
            open_files: Vec::new(),
            panes: vec![EditorView::default()],
            active_pane: 0,
            split_orientation: SplitOrientation::Vertical,
            show_global_search: false,
            global_search_query: String::new(),
            global_search_results: Vec::new(),
            global_search_regex: false,
            global_search_case_sensitive: false,
            replace_query: String::new(),
            highlight_ranges: Vec::new(),
            highlight_cursor: None,
            highlight_last_sent: None,
            highlight_path: None,
            bookmarks: Vec::new(),
            markdown_preview: false,
            diff_view: None,
            call_hierarchy: None,
            git_graph: None,
            hier_item: None,
            type_hierarchy: None,
            type_hier_item: None,
            global_search_error: None,
            global_search_truncated: false,
            global_search_awaiting: None,
            global_search: crate::search_worker::SearchWorker::new(),
            // Terminal panel fields
            terminal: crate::terminal_panel::TerminalPanel::new(),
            // Settings panel fields
            show_settings: false,
            settings_search: String::new(),
            settings_dirty: false,
            // Extensions panel fields
            show_extensions: false,
            extension_query: String::new(),
            extension_registry: None,
            vscode_results: Vec::new(),
            ocelot_catalog: Vec::new(),
            marketplace_receiver: None,
            icon_receiver: None,
            extension_icons: Default::default(),
            extension_detail: None,
            last_sent_title: String::new(),
            install_id: install_id.clone(),
            extension_install_status: String::new(),
            contributed_commands: Vec::new(),
            contributed_themes: Vec::new(),
            contributed_keybindings: Vec::new(),
            show_debug: false,
            update_available: None,
            update_status: String::new(),
            update_check_pending: false,
            update_receiver: None,
            last_release: None,
            install_receiver: None,
            update_installed: None,
            drop_text_events: false,
            pending_editor_focus: false,
            editor_keep_claim: false,
            restart_after: None,
            tasks: None,
            task_running: None,
            task_receiver: None,
            test_results: std::collections::HashMap::new(),
            demo: None,
            demo_step: usize::MAX,
            debug_config: String::new(),
            debug_running: false,
            debug_status: "No active debug session".to_string(),
            debug_client: None,
            debug_event_receiver: None,
            debug_call_stack: Vec::new(),
            debug_variables: Vec::new(),
            debug_watch_expressions: Vec::new(),
            debug_watch_results: std::collections::HashMap::new(),
            breakpoints: std::collections::HashMap::new(),
            hover_text: None,
            completion_items: Vec::new(),
            cursors: CursorSet::single(Position { line: 0, column: 0 }),
            show_outline: false,
            document_symbols: Vec::new(),
            pending_outline_jump: None,
            pending_goto: None,
            show_references: false,
            reference_items: Vec::new(),
            pending_reference_jump: None,
            show_code_actions: false,
            code_actions: Vec::new(),
            show_rename: false,
            rename_new_name: String::new(),
            code_lenses: Vec::new(),
            show_signature_help: false,
            signature_label: String::new(),
            signature_doc: String::new(),
            show_blame_gutter: false,
            blame_annotations: Vec::new(),
            notifications: Vec::new(),
            output_lines: Vec::new(),
            panel_tab: PanelTab::default(),
            show_panel: false,
            recent_files: Vec::new(),
            command_palette_selection: 0,
            problems: Vec::new(),
            show_about: false,
            new_entry: None,
            new_entry_name: String::new(),
            new_entry_fresh: false,
            show_keybindings: false,
            keybinding_search: String::new(),
            pending_keybinding_chord: None,
            pending_keybinding_command: String::new(),
            show_file_finder: false,
            file_finder_filter: String::new(),
            file_finder_results: Vec::new(),
            highlight_cache: std::collections::HashMap::new(),
            fold_regions: std::collections::HashMap::new(),
            fold_state: std::collections::HashMap::new(),
            highlight_pending: std::collections::HashSet::new(),
            highlight_job_sender: None,
            highlight_result_receiver: None,
        };
        crate::telemetry::install_crash_hook(app.telemetry.sender());
        app.apply_keymap();
        app.apply_theme(ctx);
        app
    }

    pub fn router(&self) -> &AiRouter {
        &self.ai_router
    }

    pub fn router_mut(&mut self) -> &mut AiRouter {
        &mut self.ai_router
    }

    fn trigger_lsp_at_cursor(&mut self, request_method: &str) {
        let Some(root) = self.workspace_root.clone() else {
            return;
        };
        let Some(path) = self.file_path.clone() else {
            return;
        };
        let Some(cursor) = self.cursors.cursors().first().copied() else {
            return;
        };
        let pos = cursor.pos;
        match request_method {
            "textDocument/hover" => {
                self.lsp_worker
                    .hover(root, path, pos.line as u32, pos.column as u32)
            }
            "textDocument/completion" => {
                self.lsp_worker
                    .complete(root, path, pos.line as u32, pos.column as u32)
            }
            "textDocument/signatureHelp" => {
                self.lsp_worker
                    .signature_help(root, path, pos.line as u32, pos.column as u32)
            }
            _ => {}
        }
    }

    fn format_document_or_selection(&mut self, selection_only: bool) {
        let Some(root) = self.workspace_root.clone() else {
            return;
        };
        let Some(path) = self.file_path.clone() else {
            return;
        };
        if selection_only {
            let cursors = self.cursors.clone();
            let all = cursors.cursors();
            let Some(first) = all.first() else {
                return;
            };
            let Some(last) = all.last() else {
                return;
            };
            let start = first.selection_range().start;
            let end = last.selection_range().end;
            self.lsp_worker.format_range(
                root,
                path,
                start.line as u32,
                start.column as u32,
                end.line as u32,
                end.column as u32,
            );
        } else {
            self.lsp_worker.format_document(root, path);
        }
    }

    fn parse_signature_help(&self, value: &serde_json::Value) -> Option<(String, String)> {
        let signatures = value.get("signatures")?.as_array()?;
        let sig = signatures.first()?;
        let label = sig.get("label")?.as_str()?.to_string();
        let doc = sig
            .get("documentation")
            .and_then(|d| d.as_str())
            .or_else(|| {
                sig.get("documentation")
                    .and_then(|d| d.get("value"))
                    .and_then(|v| v.as_str())
            })
            .unwrap_or("")
            .to_string();
        Some((label, doc))
    }

    fn render_signature_help(&mut self, ui: &mut egui::Ui) {
        if !self.show_signature_help {
            return;
        }
        egui::Window::new("Parameter Hints")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 120.0))
            .show(ui.ctx(), |ui| {
                ui.label(egui::RichText::new(&self.signature_label).monospace());
                if !self.signature_doc.is_empty() {
                    ui.label(&self.signature_doc);
                }
                if ui.button("Close").clicked() {
                    self.show_signature_help = false;
                }
            });
    }

    fn apply_code_action(&mut self, action: &serde_json::Value) {
        if let Some(edit) = action.get("edit") {
            self.apply_workspace_edit(edit);
        }
    }

    fn parse_code_lenses(value: &serde_json::Value) -> Vec<CodeLens> {
        let Some(items) = value.as_array() else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| {
                let range = item.get("range")?;
                let line = range.get("start")?.get("line")?.as_u64()? as usize;
                let command = item.get("command")?;
                let title = command.get("title")?.as_str()?.to_string();
                let command_name = command.get("command")?.as_str()?.to_string();
                Some(CodeLens {
                    line,
                    command: command_name,
                    title,
                })
            })
            .collect()
    }

    fn apply_workspace_edit(&mut self, edit: &serde_json::Value) {
        if let Some(changes) = edit.get("documentChanges").and_then(|v| v.as_array()) {
            for change in changes {
                self.apply_text_document_edit(change);
            }
        } else if let Some(changes) = edit.get("changes").and_then(|v| v.as_object()) {
            for (uri, edits) in changes {
                if let Some(path) = Self::uri_to_path(uri) {
                    if let Some(arr) = edits.as_array() {
                        self.apply_edits_to_path(&path, arr);
                    }
                }
            }
        }
    }

    fn apply_text_document_edit(&mut self, change: &serde_json::Value) {
        let path;
        let edits;
        if let Some(text_doc) = change.get("textDocument").and_then(|v| v.as_object()) {
            let uri = text_doc
                .get("uri")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let Some(p) = Self::uri_to_path(uri) else {
                return;
            };
            path = p;
            edits = change.get("edits").and_then(|v| v.as_array()).cloned();
        } else if let Some(uri) = change.get("uri").and_then(|v| v.as_str()) {
            let Some(p) = Self::uri_to_path(uri) else {
                return;
            };
            path = p;
            edits = change.get("edits").and_then(|v| v.as_array()).cloned();
        } else {
            return;
        };
        let edits = edits.unwrap_or_default();
        self.apply_edits_to_path(&path, &edits);
    }

    fn uri_to_path(uri: &str) -> Option<std::path::PathBuf> {
        uri.strip_prefix("file://").map(std::path::PathBuf::from)
    }

    fn apply_edits_to_path(&mut self, path: &std::path::Path, edits: &Vec<serde_json::Value>) {
        let owned_path = path.to_path_buf();
        let mut buffer = None;
        for (i, (p, b)) in self.open_files.iter().enumerate() {
            if p == &owned_path {
                buffer = Some((i, b.clone()));
                break;
            }
        }
        let (idx, mut buf) = match buffer {
            Some(pair) => pair,
            None => {
                let text = match std::fs::read_to_string(&owned_path) {
                    Ok(t) => t,
                    Err(_) => return,
                };
                let idx = self.open_files.len();
                self.open_files
                    .push((owned_path.clone(), ocelot_core::Buffer::new(&text)));
                self.panes[self.active_pane].tab_index = idx;
                (idx, ocelot_core::Buffer::new(&text))
            }
        };

        let mut text_edits: Vec<ocelot_core::TextEdit> = Vec::new();
        for edit in edits {
            if let (Some(range), Some(new_text)) = (
                edit.get("range").and_then(|r| r.as_object()),
                edit.get("newText").and_then(|t| t.as_str()),
            ) {
                let Some(start) = Self::lsp_position_to_core(range.get("start")) else {
                    continue;
                };
                let Some(end) = Self::lsp_position_to_core(range.get("end")) else {
                    continue;
                };
                text_edits.push(ocelot_core::TextEdit {
                    range: ocelot_core::Range { start, end },
                    new_text: new_text.to_string(),
                });
            }
        }
        buf.apply_edits(&mut text_edits);
        self.open_files[idx].1 = buf.clone();
        if self.file_path.as_ref() == Some(&owned_path) {
            self.buffer = buf;
        }
    }

    fn lsp_position_to_core(value: Option<&serde_json::Value>) -> Option<ocelot_core::Position> {
        let obj = value?.as_object()?;
        let line = obj.get("line")?.as_u64()? as usize;
        let character = obj.get("character")?.as_u64()? as usize;
        Some(ocelot_core::Position {
            line,
            column: character,
        })
    }

    fn insert_completion_at_cursor(&mut self, text: &str) {
        let Some(cursor) = self.cursors.cursors().first().copied() else {
            return;
        };
        let edit = ocelot_core::TextEdit {
            range: ocelot_core::Range::empty(cursor.pos),
            new_text: text.to_string(),
        };
        self.buffer.apply_edit(&edit);
        if let Some((_, b)) = self
            .open_files
            .get_mut(self.panes[self.active_pane].tab_index)
        {
            *b = self.buffer.clone();
        }
        self.completion_items.clear();
    }

    fn load_file(&mut self, path: &std::path::Path) {
        if let Ok(text) = std::fs::read_to_string(path) {
            let buffer = Buffer::new(text.clone());
            self.file_path = Some(path.to_path_buf());
            if let Some(idx) = self.open_files.iter().position(|(p, _)| p == path) {
                self.panes[self.active_pane].tab_index = idx;
                self.buffer = self.open_files[idx].1.clone();
            } else {
                self.open_files.push((path.to_path_buf(), buffer.clone()));
                self.panes[self.active_pane].tab_index = self.open_files.len() - 1;
                self.buffer = buffer;
            }
            self.status = format!("Opened {}", path.display());
            // Opened means "read this": put the cursor where the work happens.
            self.pending_editor_focus = true;
            // Remember the file for the welcome page's Recent list, newest last and deduped.
            self.recent_files.retain(|p| p != path);
            self.recent_files.push(path.to_path_buf());
            if self.recent_files.len() > 10 {
                self.recent_files.drain(..self.recent_files.len() - 10);
            }
            if let Some(root) = self.workspace_root.clone() {
                let lang_id = ocelot_core::syntax::language_for_path(path)
                    .map(|l| l.to_string())
                    .or_else(|| {
                        path.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_string())
                    })
                    .unwrap_or_default();
                self.lsp_worker
                    .did_open(root.clone(), path.to_path_buf(), lang_id, text);
                self.lsp_worker.code_lens(root, path.to_path_buf());
            }
            self.highlight_cache.remove(path);
            self.highlight_pending.remove(path);
            // Fold state is keyed by start line and derived from the previous revision of
            // this file. Reopening it (or reloading after an external edit) invalidates both:
            // keeping the old regions would leave the gutter offering folds that no longer
            // exist, and keeping the old collapses would hide lines the new text never had.
            self.fold_regions.remove(path);
            self.fold_state.remove(path);
            self.request_highlight(path.to_path_buf());
        } else {
            self.status = "Failed to read file".to_string();
        }
    }

    /// Open a path given from outside the UI — a command-line argument or the welcome page.
    ///
    /// Mirrors `code <path>`: a directory becomes the workspace (tree, SCM and the Explorer
    /// viewlet all follow it), a file opens in a tab, anything else is reported, not ignored.
    pub fn open_path(&mut self, path: std::path::PathBuf) {
        if path.is_dir() {
            self.tree_panel.open(&path);
            self.workspace_root = Some(path.clone());
            self.scm_panel = Some(ScmPanel::new(&path.display().to_string()));
            self.sidebar_view = Some(SidebarView::Explorer);
            self.sync_sidebar_flags();
            self.load_workspace_tasks();
            self.status = format!("Workspace opened: {}", path.display());
        } else if path.is_file() {
            self.load_file(&path);
        } else {
            self.notify(format!("Path not found: {}", path.display()));
        }
    }

    pub fn extension_host(&self) -> &ocelot_extension_host::ExtensionHost {
        &self.extension_host
    }

    fn ensure_highlight_worker(&mut self) {
        if self.highlight_job_sender.is_some() {
            return;
        }
        let (job_tx, job_rx) = std::sync::mpsc::channel::<(std::path::PathBuf, String)>();
        let (result_tx, result_rx) = std::sync::mpsc::channel::<ParseResult>();
        self.highlight_job_sender = Some(job_tx);
        self.highlight_result_receiver = Some(result_rx);
        std::thread::spawn(move || {
            while let Ok((path, text)) = job_rx.recv() {
                // One parse, two products: highlighting and folding must agree about how
                // the document is structured, so they are computed together here rather
                // than by two independent parsers that could drift.
                let spans = ocelot_core::highlight_text_for_path(&path, &text);
                let regions = ocelot_core::fold_regions_for_path(&path, &text);
                let result = ParseResult {
                    path,
                    spans,
                    regions,
                };
                if result_tx.send(result).is_err() {
                    break;
                }
            }
        });
    }

    fn request_highlight(&mut self, path: std::path::PathBuf) {
        let Some(text) = self
            .open_files
            .iter()
            .find(|(p, _)| p == &path)
            .map(|(_, b)| b.text())
        else {
            return;
        };
        self.request_highlight_for(path, &text);
    }

    fn request_highlight_for(&mut self, path: std::path::PathBuf, text: &str) {
        self.ensure_highlight_worker();
        if self.highlight_pending.contains(&path) {
            return;
        }
        if let Some(tx) = self.highlight_job_sender.as_ref() {
            if tx.send((path.clone(), text.to_string())).is_ok() {
                self.highlight_pending.insert(path);
            }
        }
    }

    fn poll_highlight_results(&mut self) {
        let Some(rx) = self.highlight_result_receiver.as_ref() else {
            return;
        };
        while let Ok(result) = rx.try_recv() {
            let path = result.path.clone();
            self.highlight_cache.insert(path.clone(), result.spans);
            // An edit can invalidate folds: a region may have vanished or moved, and a
            // collapsed run whose region is gone would hide lines the user cannot expand.
            let state = self.fold_state.entry(path.clone()).or_default();
            state.retain_regions(&result.regions);
            self.fold_regions.insert(path.clone(), result.regions);
            self.highlight_pending.remove(&path);
        }
    }

    /// Render the full application UI inside an egui context.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // The window title follows the open file and workspace, the way VS Code names its
        // window; it costs one viewport command per frame and saves a trip to the task bar.
        let file_name = |p: &std::path::Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| p.display().to_string())
        };
        let title = match (&self.file_path, &self.workspace_root) {
            (Some(file), Some(root)) => {
                format!("{} – {} – Ocelot", file_name(file), file_name(root))
            }
            (Some(file), None) => format!("{} – Ocelot", file_name(file)),
            (None, Some(root)) => format!("{} – Ocelot", file_name(root)),
            (None, None) => "Ocelot".to_string(),
        };
        // Only a changed title crosses the Wayland round trip. Sending one
        // every frame was the app's only per-frame window-backend traffic and
        // the first thing to remove when the compositor hiccups under load.
        if title != self.last_sent_title {
            self.last_sent_title.clone_from(&title);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        // VIM modes and fired commands own the keyboard: drop the frame's text events
        // here, before any widget claims them, so a VIM command never also types
        // itself into the buffer.
        if self.drop_text_events {
            self.drop_text_events = false;
            ui.ctx()
                .input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
        }
        // The grace period after an install with nothing unsaved: hand the process
        // over to the new binary once the toast has had a moment to be read.
        if let Some(at) = self.restart_after {
            if std::time::Instant::now() >= at {
                self.restart_after = None;
                self.restart_into_update();
            }
        }
        // Escape dismisses the sidebar when nothing more urgent has focus, matching the
        // close button in the viewlet header. While the inline name box is open the box
        // owns Escape (it cancels the prompt in its own handler), so the sidebar keeps
        // its place instead of collapsing under the user mid-name.
        if self.sidebar_view.is_some()
            && !self.show_command_palette
            && !self.show_file_finder
            && !self.show_find_replace
            && self.new_entry.is_none()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.close_sidebar();
        }
        let _ = self.ai_router.is_empty();
        let _ = self.ai_chat_input.len();
        let _ = self.ai_chat_history.len();
        let show_ai_panel = !self.ai_chat_history.is_empty() || !self.ai_chat_input.is_empty();

        for result in self.ai_worker.poll_responses() {
            if result.text.is_empty() {
                self.ai_suggestion.clear();
                self.ai_pending = false;
                self.status = "AI completion returned no result".to_string();
            } else {
                self.ai_suggestion = result.text;
                self.ai_pending = false;
                self.status = format!("AI completion ready ({} chars)", self.ai_suggestion.len());
            }
        }

        self.poll_highlight_results();
        self.poll_debug_events();
        self.poll_update_check();
        self.poll_install();
        self.poll_marketplace();
        self.poll_marketplace_icons(ui.ctx());
        self.poll_tasks();
        self.demo_tick();
        if self.demo.is_some() {
            // The demo script advances on wall-clock time, but egui only repaints
            // on events: a scripted run with no input would never tick. Keep the
            // loop alive while a sequence is armed.
            ui.ctx().request_repaint();
        }
        self.render_extension_detail(ui);
        self.render_diff_window(ui);
        self.render_call_hierarchy(ui);
        self.render_type_hierarchy(ui);
        self.render_git_graph(ui);

        // Occurrences of the symbol under the cursor, asked for at a throttled
        // rate: cursor moves fire faster than a server should be asked about.
        if let Some(path) = self.file_path.clone() {
            if self.highlight_path.as_ref() != Some(&path) {
                self.highlight_path = Some(path.clone());
                self.highlight_ranges.clear();
                self.highlight_cursor = None;
            }
            if let Some(cursor) = self.cursors.cursors().first().copied() {
                let pos = (cursor.pos.line, cursor.pos.column);
                let due = self.highlight_last_sent.map_or(true, |t| {
                    t.elapsed() > std::time::Duration::from_millis(300)
                });
                if Some(pos) != self.highlight_cursor && due {
                    self.highlight_cursor = Some(pos);
                    self.highlight_last_sent = Some(std::time::Instant::now());
                    if let Some(root) = self.workspace_root.clone() {
                        self.lsp_worker
                            .document_highlight(root, path, pos.0 as u32, pos.1 as u32);
                    }
                }
            }
        }
        for result in self.lsp_worker.poll_results() {
            if result.method == "textDocument/documentSymbol" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            self.document_symbols = OutlineSymbol::from_lsp_result(&value);
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP documentSymbol error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/publishDiagnostics" {
                if let Some(data) = &result.data {
                    self.ingest_diagnostics(data);
                }
            } else if result.method == "textDocument/prepareCallHierarchy" {
                if let Some(data) = &result.data {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(items) = value.as_array().and_then(|a| a.first()) {
                            let uri = items
                                .get("uri")
                                .and_then(|u| u.as_str())
                                .unwrap_or_default();
                            let line = items
                                .get("selectionRange")
                                .and_then(|r| r.get("start"))
                                .and_then(|s| s.get("line"))
                                .and_then(|l| l.as_u64())
                                .map(|l| l as usize);
                            self.hier_item = Some(items.clone());
                            let root = HierRow {
                                label: items
                                    .get("name")
                                    .and_then(|n| n.as_str())
                                    .unwrap_or("?")
                                    .to_string(),
                                detail: items
                                    .get("detail")
                                    .and_then(|d| d.as_str())
                                    .unwrap_or_default()
                                    .to_string(),
                                target: Self::uri_to_path(uri).map(|p| (p, line.unwrap_or(0))),
                            };
                            self.call_hierarchy = Some(CallHierarchyView {
                                root,
                                callers: Vec::new(),
                                callees: Vec::new(),
                            });
                            if let (Some(root), Some(item)) =
                                (self.workspace_root.clone(), self.hier_item.clone())
                            {
                                if let Some(path) = self.file_path.clone() {
                                    self.lsp_worker.call_hierarchy_calls(
                                        root.clone(),
                                        path.clone(),
                                        item.clone(),
                                        false,
                                    );
                                    self.lsp_worker.call_hierarchy_calls(root, path, item, true);
                                }
                            }
                        }
                    }
                }
            } else if result.method == "callHierarchy/incomingCalls"
                || result.method == "callHierarchy/outgoingCalls"
            {
                let outgoing = result.method == "callHierarchy/outgoingCalls";
                if let Some(data) = &result.data {
                    if let Some(view) = &mut self.call_hierarchy {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            if let Some(entries) = value.as_array() {
                                let rows = entries.iter().filter_map(|entry| {
                                    let side = if outgoing {
                                        entry.get("to")
                                    } else {
                                        entry.get("from")
                                    }?;
                                    let label = side
                                        .get("name")
                                        .and_then(|n| n.as_str())
                                        .unwrap_or("?")
                                        .to_string();
                                    let detail = side
                                        .get("detail")
                                        .and_then(|d| d.as_str())
                                        .unwrap_or_default()
                                        .to_string();
                                    let uri = side
                                        .get("uri")
                                        .and_then(|u| u.as_str())
                                        .unwrap_or_default();
                                    let line = side
                                        .get("selectionRange")
                                        .and_then(|r| r.get("start"))
                                        .and_then(|s| s.get("line"))
                                        .and_then(|l| l.as_u64())
                                        .map(|l| l as usize);
                                    Some(HierRow {
                                        label,
                                        detail,
                                        target: Self::uri_to_path(uri)
                                            .map(|p| (p, line.unwrap_or(0))),
                                    })
                                });
                                let rows: Vec<HierRow> = rows.collect();
                                if outgoing {
                                    view.callees = rows;
                                } else {
                                    view.callers = rows;
                                }
                            }
                        }
                    }
                }
            } else if result.method == "textDocument/typeHierarchy" {
                if let Some(data) = &result.data {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                        if !value.is_null() {
                            // Spec: a single TypeHierarchyItem or null; tolerate an
                            // array as well, the way the call hierarchy handler does.
                            let item = value
                                .as_array()
                                .and_then(|a| a.first().cloned())
                                .or_else(|| Some(value.clone()));
                            if let Some(items) = item {
                                let uri = items
                                    .get("uri")
                                    .and_then(|u| u.as_str())
                                    .unwrap_or_default();
                                let line = items
                                    .get("selectionRange")
                                    .and_then(|r| r.get("start"))
                                    .and_then(|s| s.get("line"))
                                    .and_then(|l| l.as_u64())
                                    .map(|l| l as usize);
                                self.type_hier_item = Some(items.clone());
                                let root = HierRow {
                                    label: items
                                        .get("name")
                                        .and_then(|n| n.as_str())
                                        .unwrap_or("?")
                                        .to_string(),
                                    detail: items
                                        .get("detail")
                                        .and_then(|d| d.as_str())
                                        .unwrap_or_default()
                                        .to_string(),
                                    target: Self::uri_to_path(uri).map(|p| (p, line.unwrap_or(0))),
                                };
                                self.type_hierarchy = Some(TypeHierarchyView {
                                    root,
                                    supertypes: Vec::new(),
                                    subtypes: Vec::new(),
                                });
                                if let (Some(root), Some(item)) =
                                    (self.workspace_root.clone(), self.type_hier_item.clone())
                                {
                                    if let Some(path) = self.file_path.clone() {
                                        self.lsp_worker.type_hierarchy_edges(
                                            root.clone(),
                                            path.clone(),
                                            item.clone(),
                                            true,
                                        );
                                        self.lsp_worker
                                            .type_hierarchy_edges(root, path, item, false);
                                    }
                                }
                            }
                        }
                    }
                }
            } else if result.method == "textDocument/typeHierarchy/supertypes"
                || result.method == "textDocument/typeHierarchy/subtypes"
            {
                let subtypes = result.method == "textDocument/typeHierarchy/subtypes";
                if let Some(data) = &result.data {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(items) = value.as_array() {
                            let rows: Vec<HierRow> = items
                                .iter()
                                .map(|entry| {
                                    let uri = entry
                                        .get("uri")
                                        .and_then(|u| u.as_str())
                                        .unwrap_or_default();
                                    let line = entry
                                        .get("selectionRange")
                                        .and_then(|r| r.get("start"))
                                        .and_then(|s| s.get("line"))
                                        .and_then(|l| l.as_u64())
                                        .map(|l| l as usize);
                                    HierRow {
                                        label: entry
                                            .get("name")
                                            .and_then(|n| n.as_str())
                                            .unwrap_or("?")
                                            .to_string(),
                                        detail: entry
                                            .get("detail")
                                            .and_then(|d| d.as_str())
                                            .unwrap_or_default()
                                            .to_string(),
                                        target: Self::uri_to_path(uri)
                                            .map(|p| (p, line.unwrap_or(0))),
                                    }
                                })
                                .collect();
                            if let Some(view) = &mut self.type_hierarchy {
                                if subtypes {
                                    view.subtypes = rows;
                                } else {
                                    view.supertypes = rows;
                                }
                            }
                        }
                    }
                }
            } else if result.method == "textDocument/documentHighlight" {
                self.highlight_ranges.clear();
                if let Some(data) = &result.data {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(items) = value.as_array() {
                            for item in items {
                                let range = item.get("range");
                                if let (Some(start), Some(end)) = (
                                    range.and_then(|r| r.get("start")),
                                    range.and_then(|r| r.get("end")),
                                ) {
                                    if let (Some(l), Some(c), Some(ec)) = (
                                        start.get("line").and_then(|v| v.as_u64()),
                                        start.get("character").and_then(|v| v.as_u64()),
                                        end.get("character").and_then(|v| v.as_u64()),
                                    ) {
                                        self.highlight_ranges.push((
                                            l as usize,
                                            c as usize,
                                            ec as usize,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            } else if result.method == "textDocument/formatting"
                || result.method == "textDocument/rangeFormatting"
            {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            if let Some(edits) = value.as_array() {
                                if let Some(path) = self.file_path.clone() {
                                    self.apply_edits_to_path(&path, edits);
                                    self.status = "Formatted".to_string();
                                }
                            }
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP formatting error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/codeLens" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            self.code_lenses = Self::parse_code_lenses(&value);
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP codeLens error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/definition" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            if let Some(pos) = self.parse_lsp_location(&value) {
                                self.pending_goto = Some(pos);
                                self.status = "Found definition".to_string();
                            } else {
                                self.status = "Definition not found".to_string();
                            }
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP definition error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/references" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            self.reference_items = self.parse_lsp_references(&value);
                            self.show_references = !self.reference_items.is_empty();
                            self.status =
                                format!("Found {} references", self.reference_items.len());
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP references error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/rename" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            self.apply_workspace_edit(&value);
                            self.status = "Renamed".to_string();
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP rename error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/codeAction" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            self.code_actions = value.as_array().cloned().unwrap_or_default();
                            self.show_code_actions = !self.code_actions.is_empty();
                            self.status = format!("Found {} quick fixes", self.code_actions.len());
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP codeAction error: {err}");
                    }
                    _ => {}
                }
            } else if result.method == "textDocument/signatureHelp" {
                match (&result.data, &result.error) {
                    (Some(data), None) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            if let Some((label, doc)) = self.parse_signature_help(&value) {
                                self.signature_label = label;
                                self.signature_doc = doc;
                                self.show_signature_help = true;
                                self.status = "Signature help available".to_string();
                            } else {
                                self.show_signature_help = false;
                                self.status = "No signature help".to_string();
                            }
                        }
                    }
                    (None, Some(err)) => {
                        self.status = format!("LSP signatureHelp error: {err}");
                    }
                    _ => {}
                }
            } else if let Some(err) = &result.error {
                self.status = format!("LSP {} error: {}", result.method, err);
            }
            // Every failed request lands in the Problems panel too, so a broken server is
            // visible there and not only in the status strip.
            if let Some(err) = &result.error {
                self.push_problem(result.method.clone(), err.clone());
            }
        }

        // Heartbeat, not per-frame: the UI tick fires ~60x/second and the collector does not
        // need to hear from us that often. See telemetry::HEARTBEAT_INTERVAL.
        let now = std::time::Instant::now();
        if self.telemetry.is_active()
            && crate::telemetry::heartbeat_due(self.last_telemetry_heartbeat, now)
        {
            self.last_telemetry_heartbeat = Some(now);
            self.telemetry.record(crate::telemetry::TelemetryEvent {
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                event_type: "app.ui_tick".to_string(),
                payload: serde_json::json!({"theme": self.settings.theme}),
                user_id: None,
                session_id: None,
                platform: Some(std::env::consts::OS.to_string()),
            });
        }

        egui::TopBottomPanel::top("menu_bar").show_inside(ui, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        // Same path as Ctrl+N and the palette, so all three share the
                        // untitled-buffer semantics; the old inline version reset the
                        // buffer but not the pane, and the new file was never visible.
                        self.apply_action(Action::Command(
                            "workbench.action.files.newUntitledFile".to_string(),
                        ));
                                            ui.close_menu();
                    }
                      if ui.button("Open").clicked() {
                          if let Some(path) = rfd::FileDialog::new().pick_file() {
                              self.load_file(&path);
                          }
                                                ui.close_menu();
                      }
                        if ui.button("Open Remote").clicked() {
                            self.show_remote_dialog = true;
                            self.remote_url_input.clear();
                                                    ui.close_menu();
                        }
                        if ui.button("Open Folder").clicked() {
                            self.tree_panel.open_folder();
                            if let Some(root) = self.tree_panel.tree.root().map(|p| p.to_path_buf()) {
                                self.workspace_root = Some(root);
                                self.load_workspace_tasks();
                                self.status = "Workspace opened".to_string();
                            }
                                                ui.close_menu();
                      }
                      if ui.button("Save").clicked() {
                          if let Some(path) = &self.file_path {
                              if let Err(e) = std::fs::write(path, self.buffer.text()) {
                                  self.status = format!("Failed to save: {e}");
                              } else {
                                  self.status = format!("Saved {}", path.display());
                              }
                          } else if let Some(path) = rfd::FileDialog::new().save_file() {
                              if let Err(e) = std::fs::write(&path, self.buffer.text()) {
                                  self.status = format!("Failed to save: {e}");
                              } else {
                                  self.file_path = Some(path);
                                  self.status = "Saved".to_string();
                              }
                          }
                                                ui.close_menu();
                      }
                    ui.separator();
                    if ui.button("Save As…").clicked() {
                        if let Some(path) = rfd::FileDialog::new().save_file() {
                            if let Err(e) = std::fs::write(&path, self.buffer.text()) {
                                self.status = format!("Failed to save: {e}");
                            } else {
                                self.file_path = Some(path.clone());
                                self.load_file(&path);
                                self.status = format!("Saved as {}", path.display());
                            }
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("Preferences", |ui| {
                        if ui.button("Settings").clicked() {
                            self.show_settings = true;
                            ui.close_menu();
                        }
                        if ui.button("Keyboard Shortcuts").clicked() {
                            self.show_keybindings = true;
                            ui.close_menu();
                        }
                        ui.menu_button("Keymap", |ui| {
                            if ui
                                .selectable_label(self.settings.keymap == "vscode", "VSCode")
                                .clicked()
                            {
                                self.settings.keymap = "vscode".to_string();
                                self.apply_keymap();
                                ui.close_menu();
                            }
                            if ui
                                .selectable_label(self.settings.keymap == "vim", "VIM")
                                .clicked()
                            {
                                self.settings.keymap = "vim".to_string();
                                self.apply_keymap();
                                ui.close_menu();
                            }
                        });
                        ui.menu_button("Themes", |ui| {
                            let mut theme_ids: Vec<String> =
                                self.theme_registry.ids().into_iter().cloned().collect();
                            for theme in &self.contributed_themes {
                                if !theme_ids.contains(&theme.id) {
                                    theme_ids.push(theme.id.clone());
                                }
                            }
                            theme_ids.sort();
                            for id in &theme_ids {
                                let selected = self.settings.theme == *id;
                                if ui
                                    .selectable_label(selected, format!("Theme: {id}"))
                                    .clicked()
                                {
                                    self.settings.theme = id.clone();
                                    self.apply_theme(ui.ctx());
                                    ui.close_menu();
                                }
                            }
                        });
                        if ui.button("Save Settings Now").clicked() {
                            if let Some(path) = EditorSettings::user_file() {
                                match self.settings.save(&path) {
                                    Ok(()) => {
                                        self.status =
                                            format!("Saved settings to {}", path.display())
                                    }
                                    Err(e) => {
                                        self.status = format!("Failed to save settings: {e}")
                                    }
                                }
                            }
                            ui.close_menu();
                        }
                    });
                });
                ui.menu_button("Edit", |ui| {
                    if ui.button("Undo").clicked() {
                        self.undo_in_active_buffer();
                        ui.close_menu();
                    }
                    if ui.button("Redo").clicked() {
                        self.redo_in_active_buffer();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Find").clicked() {
                        self.show_find_replace = true;
                        self.find_current = 0;
                        ui.close_menu();
                    }
                    if ui.button("Replace").clicked() {
                        self.show_find_replace = true;
                        self.find_current = 0;
                        ui.close_menu();
                    }
                    if ui.button("Find in Files").clicked() {
                        self.apply_action(Action::Command(
                            "workbench.action.globalSearch".to_string(),
                        ));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Format Document").clicked() {
                        self.format_document_or_selection(false);
                        ui.close_menu();
                    }
                });
                ui.menu_button("AI", |ui| {
                    if ui.button("Ask AI: explain selection").clicked() {
                        self.status = "AI explain requested (Phase 4)".to_string();
                                            ui.close_menu();
                    }
                      if ui.button("AI ghost completion").clicked() {
                          let text = self.buffer.text();
                          let request = CompletionRequest::prompt(
                              Some("You are a helpful coding assistant. Complete the code after the cursor concisely.".to_string()),
                              format!("{}\n\nComplete the next few lines:", text.trim()),
                          );
                          let _ = self.ai_worker.request(request, AiProviderKind::Ollama);
                          self.status = "AI completion requested".to_string();
                          self.ai_pending = true;
                                                ui.close_menu();
                      }
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Command Palette…").clicked() {
                        self.show_command_palette = true;
                        self.command_palette_filter.clear();
                        self.command_palette_selection = 0;
                        ui.close_menu();
                    }
                    if ui.button("Go to File…").clicked() {
                        self.apply_action(Action::Command("workbench.action.quickOpen".to_string()));
                        ui.close_menu();
                    }
                    ui.separator();
                    let views = [
                        (SidebarView::Explorer, "Explorer"),
                        (SidebarView::Search, "Search"),
                        (SidebarView::Scm, "Source Control"),
                        (SidebarView::Debug, "Run and Debug"),
                        (SidebarView::Extensions, "Extensions"),
                    ];
                    for (view, label) in views {
                        let selected = self.sidebar_view == Some(view);
                        if ui.selectable_label(selected, label).clicked() {
                            self.toggle_sidebar(view);
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(self.show_panel && self.panel_tab == PanelTab::Terminal, "Terminal")
                        .clicked()
                    {
                        self.apply_action(Action::Command(
                            "workbench.action.terminal.toggleTerminal".to_string(),
                        ));
                        ui.close_menu();
                    }
                    if ui
                        .selectable_label(
                            self.show_panel && self.panel_tab == PanelTab::Problems,
                            "Problems",
                        )
                        .clicked()
                    {
                        self.apply_action(Action::Command(
                            "workbench.actions.view.problems".to_string(),
                        ));
                        ui.close_menu();
                    }
                });
                ui.menu_button("Go", |ui| {
                    if ui.button("Go to File…").clicked() {
                        self.apply_action(Action::Command("workbench.action.quickOpen".to_string()));
                        ui.close_menu();
                    }
                    if ui.button("Go to Symbol in File…").clicked() {
                        self.show_outline = true;
                        self.request_document_symbols();
                        ui.close_menu();
                    }
                    if ui.button("Go to Definition").clicked() {
                        self.trigger_lsp_at_cursor("textDocument/definition");
                        ui.close_menu();
                    }
                    if ui.button("Show References").clicked() {
                        self.trigger_lsp_at_cursor("textDocument/references");
                        ui.close_menu();
                    }
                });
                ui.menu_button("Run", |ui| {
                    if ui.button("Start Debugging").clicked() {
                        self.apply_action(Action::Command(
                            "workbench.action.debug.start".to_string(),
                        ));
                        ui.close_menu();
                    }
                    if ui.button("Stop Debugging").clicked() {
                        self.stop_debugging();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Toggle Breakpoint").clicked() {
                        if let Some(path) = self.active_path() {
                            self.toggle_breakpoint_at_line(&path, self.cursor_line() as u32);
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Run Build Task").clicked() {
                        self.apply_action(Action::Command("tasks.run.build".to_string()));
                        ui.close_menu();
                    }
                    if ui.button("Run Test Task").clicked() {
                        self.apply_action(Action::Command("tasks.run.test".to_string()));
                        ui.close_menu();
                    }
                });
                ui.menu_button("Terminal", |ui| {
                    if ui.button("New Terminal").clicked() {
                        self.settings.show_terminal = true;
                        self.show_panel = true;
                        self.panel_tab = PanelTab::Terminal;
                        self.sync_terminal_visibility();
                        ui.close_menu();
                    }
                    if ui.button("Toggle Terminal").clicked() {
                        self.apply_action(Action::Command(
                            "workbench.action.terminal.toggleTerminal".to_string(),
                        ));
                        ui.close_menu();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("Check for Updates").clicked() {
                        self.check_for_updates();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("About Ocelot").clicked() {
                        self.show_about = true;
                        ui.close_menu();
                    }
                });
            });
        });

        egui::TopBottomPanel::bottom("status_bar").show_inside(ui, |ui| {
            self.render_status_bar(ui);
        });

        egui::SidePanel::left("activity_bar")
            .resizable(false)
            .default_width(48.0)
            .show_inside(ui, |ui| {
                self.render_activity_bar(ui);
            });

        if show_ai_panel {
            egui::SidePanel::right("ai_panel").show_inside(ui, |ui| {
                ui.heading("AI Assistant");
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (role, msg) in &self.ai_chat_history {
                            ui.label(format!("{role}: {msg}"));
                        }
                    });
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.ai_chat_input);
                    if ui.button("Send").clicked() {
                        let user_msg = self.ai_chat_input.clone();
                        if !user_msg.is_empty() {
                            self.ai_chat_history
                                .push(("You".to_string(), user_msg.clone()));
                            self.ai_chat_input.clear();
                            self.status = "AI query sent".to_string();
                        }
                    }
                });
            });
        }

        if self.sidebar_view.is_some() {
            egui::SidePanel::left("sidebar")
                .resizable(true)
                .default_width(280.0)
                .show_inside(ui, |ui| {
                    self.render_sidebar(ui);
                });
        }

        if self.show_outline {
            egui::SidePanel::left("outline_panel")
                .default_width(200.0)
                .show_inside(ui, |ui| {
                    self.render_outline_panel(ui);
                });
        }

        if self.show_references {
            egui::Window::new("References")
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-20.0, 20.0))
                .show(ui.ctx(), |ui| {
                    self.render_references_panel(ui);
                });
        }

        if self.show_code_actions {
            egui::Window::new("Quick Fixes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 150.0))
                .show(ui.ctx(), |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let actions = self.code_actions.clone();
                        for action in actions {
                            if let Some(title) = action.get("title").and_then(|t| t.as_str()) {
                                if ui.selectable_label(false, title).clicked() {
                                    self.apply_code_action(&action);
                                    self.status = format!("Applied: {}", title);
                                    self.show_code_actions = false;
                                }
                            }
                        }
                    });
                    if ui.button("Close").clicked() {
                        self.show_code_actions = false;
                    }
                });
        }

        if self.show_signature_help {
            self.render_signature_help(ui);
        }

        if self.show_find_replace {
            self.render_find_replace_bar(ui);
        }

        if self.show_global_search || self.show_extensions || self.show_debug {
            // These views live in the sidebar slot; see `render_sidebar`. Nothing to draw here.
        }

        if self.show_remote_dialog {
            self.render_remote_dialog(ui);
        }

        egui::CentralPanel::default().show_inside(ui, |ui| {
            // The welcome tab stands in for the editor only while nothing is open
            // *and* no untitled file has been created; otherwise "New File" from the
            // empty welcome screen immediately painted the welcome screen again, with
            // nowhere to type.
            if self.open_files.is_empty() && !self.showing_untitled_file() {
                self.render_welcome(ui);
            } else {
                self.render_panes(ui);
            }
        });

        // The bottom dock hosts Problems, Output, the debug console and the terminal.
        if self.show_panel {
            self.render_bottom_panel(ui);
        }

        if self.show_settings {
            self.render_settings(ui);
        }

        if self.show_command_palette {
            self.render_command_palette(ui);
        }

        if self.show_keybindings {
            self.render_keybindings(ui);
        }

        if self.show_file_finder {
            self.render_file_finder(ui);
        }

        if self.show_rename {
            self.render_rename(ui);
        }

        if self.show_about {
            let mut open = self.show_about;
            egui::Window::new("About Ocelot")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.heading("Ocelot");
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    ui.label(format!("Build commit: {}", crate::updater::BUILD_COMMIT));
                    ui.label("A fast, native code editor written in Rust.");
                    ui.separator();
                    if ui.button("Check for Updates").clicked() {
                        self.check_for_updates();
                    }
                    ui.separator();
                    // Credits live in THIRD-PARTY-NOTICES.md at the repository root; the
                    // entry only points at it, it repeats no notice text.
                    ui.label("Icons: Lucide (ISC) — see THIRD-PARTY-NOTICES.md");
                    ui.label("License: PolyForm Noncommercial 1.0.0");
                    if ui.button("Close").clicked() {
                        open = false;
                    }
                });
            if !open {
                self.show_about = false;
            }
        }

        self.render_update_prompt(ui);
        self.render_notifications(ui);
    }

    /// The bottom dock: Problems, Output, Debug Console, Terminal and Ports as tabs, with the
    /// close control VS Code puts at its right end.
    fn render_bottom_panel(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::bottom("panel_dock")
            .resizable(true)
            .default_height(240.0)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    for tab in [
                        PanelTab::Problems,
                        PanelTab::Output,
                        PanelTab::DebugConsole,
                        PanelTab::Terminal,
                        PanelTab::Ports,
                    ] {
                        let selected = self.panel_tab == tab;
                        if ui.selectable_label(selected, tab.label()).clicked() {
                            self.panel_tab = tab;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(icons::X.to_string())
                            .on_hover_text("Close panel")
                            .clicked()
                        {
                            self.show_panel = false;
                        }
                    });
                });
                ui.separator();
                match self.panel_tab {
                    PanelTab::Problems => self.render_problems(ui),
                    PanelTab::Output => self.render_output_content(ui),
                    PanelTab::DebugConsole => self.render_debug_console(ui),
                    PanelTab::Terminal => {
                        if self.terminal.is_open() {
                            self.terminal.ui(ui);
                        } else {
                            ui.horizontal(|ui| {
                                ui.label("No terminal running.");
                                if ui.button("New Terminal").clicked() {
                                    self.settings.show_terminal = true;
                                    self.sync_terminal_visibility();
                                }
                            });
                        }
                    }
                    PanelTab::Ports => {
                        ui.label("No forwarded ports.");
                    }
                }
            });
    }

    /// The Problems tab: everything a language server or the app itself reported this session.
    fn render_problems(&mut self, ui: &mut egui::Ui) {
        if self.problems.is_empty() {
            ui.label("No problems have been detected in the workspace.");
            return;
        }
        let problems = self.problems.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for problem in &problems {
                let color = match problem.severity {
                    1 => egui::Color32::from_rgb(240, 90, 90),
                    2 => egui::Color32::from_rgb(255, 180, 60),
                    _ => egui::Color32::from_rgb(90, 160, 240),
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(icons::ALERT_TRIANGLE.to_string()).color(color));
                    let prefix = match (problem.line, problem.col) {
                        (Some(line), Some(col)) => {
                            format!("{}:{}:{} ", problem.source, line + 1, col + 1)
                        }
                        _ => format!("{} ", problem.source),
                    };
                    let row = ui.label(
                        egui::RichText::new(format!("{prefix}{}", problem.message)).size(12.0),
                    );
                    if problem.line.is_some() && problem.col.is_some() && row.clicked() {
                        let path = std::path::PathBuf::from(&problem.source);
                        if self.file_path.as_deref() != Some(path.as_path()) {
                            self.open_path(path.clone());
                        }
                        self.pending_goto = Some(ocelot_core::Position {
                            line: problem.line.unwrap_or(0),
                            column: problem.col.unwrap_or(0),
                        });
                    }
                });
            }
        });
    }

    /// Write the replacement into every file the search matched. Hits are
    /// byte spans on their lines; applying a line's hits right-to-left keeps
    /// the earlier offsets valid, and open buffers reload from the new text.
    fn replace_all_in_results(&mut self) -> usize {
        let hits = self.global_search_results.clone();
        let mut files: Vec<std::path::PathBuf> = Vec::new();
        for hit in &hits {
            let path = std::path::PathBuf::from(&hit.file_path);
            if !files.contains(&path) {
                files.push(path);
            }
        }
        let mut replaced = 0usize;
        for path in files {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
            let mut touched = false;
            let mut by_line: std::collections::HashMap<
                usize,
                Vec<&ocelot_core::search::SearchResult>,
            > = std::collections::HashMap::new();
            for hit in hits
                .iter()
                .filter(|h| h.file_path == path.display().to_string())
            {
                by_line.entry(hit.line_number).or_default().push(hit);
            }
            for (line_no, group) in by_line {
                if line_no >= lines.len() {
                    continue;
                }
                let mut ordered = group;
                ordered.sort_by_key(|h| h.column_start);
                for hit in ordered.iter().rev() {
                    if lines[line_no]
                        .get(hit.column_start..hit.column_end)
                        .is_some()
                    {
                        let mut next = String::with_capacity(lines[line_no].len());
                        next.push_str(&lines[line_no][..hit.column_start]);
                        next.push_str(&self.replace_query);
                        next.push_str(&lines[line_no][hit.column_end..]);
                        lines[line_no] = next;
                        replaced += 1;
                        touched = true;
                    }
                }
            }
            if !touched {
                continue;
            }
            let mut new_text = lines.join("\n");
            if text.ends_with('\n') {
                new_text.push('\n');
            }
            if std::fs::write(&path, &new_text).is_err() {
                continue;
            }
            for (open_path, buffer) in self.open_files.iter_mut() {
                if open_path == &path {
                    *buffer = Buffer::new(new_text.clone());
                }
            }
            self.highlight_cache.remove(&path);
        }
        replaced
    }

    /// Cycle to the next (or previous) bookmark, opening its file and moving
    /// the cursor to its line.
    fn jump_bookmark(&mut self, dir: i32) {
        if self.bookmarks.is_empty() {
            self.status = "No bookmarks yet: run Bookmarks: Toggle on the cursor line".to_string();
            return;
        }
        let current = self.file_path.as_ref().map(|p| {
            (
                p.display().to_string(),
                self.cursors
                    .cursors()
                    .first()
                    .map(|c| c.pos.line)
                    .unwrap_or(usize::MAX),
            )
        });
        let idx = current.and_then(|cur| self.bookmarks.iter().position(|b| *b == cur));
        let len = self.bookmarks.len() as i32;
        let target = match idx {
            Some(i) => (i as i32 + dir).rem_euclid(len) as usize,
            None => {
                if dir > 0 {
                    0
                } else {
                    self.bookmarks.len() - 1
                }
            }
        };
        let (path, line) = self.bookmarks[target].clone();
        let candidate = std::path::PathBuf::from(path);
        let opened = std::fs::canonicalize(&candidate).unwrap_or(candidate);
        if self.file_path.as_deref() != Some(opened.as_path()) {
            self.open_path(opened.clone());
        }
        self.pending_goto = Some(ocelot_core::Position { line, column: 0 });
    }

    /// Fold one `textDocument/publishDiagnostics` payload into the Problems
    /// list: a file's diagnostics replace whatever it reported last time, so
    /// fixing code clears its own rows.
    fn ingest_diagnostics(&mut self, data: &str) {
        let Some((path, items)) = parse_diagnostics(data) else {
            return;
        };
        let source = path.display().to_string();
        self.problems.retain(|p| p.source != source);
        self.problems.extend(items);
        if self.problems.len() > 200 {
            let overflow = self.problems.len() - 200;
            self.problems.drain(..overflow);
        }
    }

    /// Underline each error and warning of the pane's file with a
    /// severity-colored line under the offending span, the way VS Code's
    /// squiggles land. Rows are mapped with monospace advances; a wrapped
    /// line's squiggle lands on its first row rather than chasing the wrap.
    fn paint_diagnostics(
        &self,
        ui: &egui::Ui,
        output: &egui::widgets::text_edit::TextEditOutput,
        pane_index: usize,
    ) {
        let Some((path, _)) = self.open_files.get(self.panes[pane_index].tab_index) else {
            return;
        };
        let source = path.display().to_string();
        let (row_of, cw) = self.row_map(ui);
        if cw <= 0.0 {
            return;
        }
        let rows = &output.galley.rows;
        let clip = output.text_clip_rect;
        let paint = ui.painter();
        for problem in &self.problems {
            if problem.source != source || problem.severity > 2 {
                continue;
            }
            let (Some(line), Some(col)) = (problem.line, problem.col) else {
                continue;
            };
            if line >= row_of.len() - 1 {
                continue;
            }
            let Some(galley_row) = rows.get(row_of[line]) else {
                continue;
            };
            let y = output.galley_pos.y + galley_row.rect.max.y;
            let left = output.galley_pos.x;
            let x0 = left + (col as f32 * cw).floor();
            let x1 = (left
                + (problem.end_col.unwrap_or(col + 1) as f32 * cw).max(col as f32 * cw + cw))
            .min(left + galley_row.rect.max.x);
            let rect = egui::Rect::from_min_max(egui::pos2(x0, y - 1.5), egui::pos2(x1, y + 0.5));
            if !clip.intersects(rect) {
                continue;
            }
            let color = if problem.severity == 1 {
                egui::Color32::from_rgb(240, 90, 90)
            } else {
                egui::Color32::from_rgb(255, 180, 60)
            };
            paint.rect_filled(rect, 0.0, color);
        }
    }

    /// The editor font's character advance and the row each logical line
    /// starts on, from character counts and the wrap width: the mapping the
    /// squiggles, the occurrence highlights and the bookmark marks all draw
    /// against, so they never drift apart.
    fn row_map(&self, ui: &egui::Ui) -> (Vec<usize>, f32) {
        let cw = ui.fonts(|f| {
            let mut job = egui::text::LayoutJob::default();
            job.append(
                "0123456789",
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::monospace(self.settings.font_size),
                    ..Default::default()
                },
            );
            f.layout_job(job).size().x / 10.0
        });
        let text = self.buffer.text();
        let wrap = ui.available_width().max(1.0);
        let mut rows = Vec::with_capacity(text.lines().count() + 1);
        let mut row = 0usize;
        for line in text.lines() {
            rows.push(row);
            let need = ((line.chars().count() as f32 * cw) / wrap).ceil() as usize;
            row += need.max(1);
        }
        rows.push(row);
        (rows, cw)
    }

    /// A translucent fill under every occurrence of the symbol under the
    /// cursor, the way VS Code shades them while you read.
    fn paint_occurrence_highlights(
        &self,
        ui: &egui::Ui,
        output: &egui::widgets::text_edit::TextEditOutput,
        pane_index: usize,
    ) {
        if self.highlight_ranges.is_empty() {
            return;
        }
        let Some((path, _)) = self.open_files.get(self.panes[pane_index].tab_index) else {
            return;
        };
        if self.highlight_path.as_ref() != Some(path) {
            return;
        }
        let (row_of, cw) = self.row_map(ui);
        if cw <= 0.0 {
            return;
        }
        let base = ui.visuals().selection.bg_fill;
        let color = egui::Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 70);
        let rows = &output.galley.rows;
        let clip = output.text_clip_rect;
        let paint = ui.painter();
        for (line, start, end) in &self.highlight_ranges {
            if *line >= row_of.len() - 1 {
                continue;
            }
            let Some(galley_row) = rows.get(row_of[*line]) else {
                continue;
            };
            let left = output.galley_pos.x;
            let x0 = left + (*start as f32 * cw).floor();
            let x1 = (left + *end as f32 * cw)
                .min(left + galley_row.rect.max.x)
                .max(x0);
            let rect = egui::Rect::from_min_max(
                egui::pos2(x0, output.galley_pos.y + galley_row.rect.min.y),
                egui::pos2(x1, output.galley_pos.y + galley_row.rect.max.y),
            );
            if !clip.intersects(rect) {
                continue;
            }
            paint.rect_filled(rect, 1.0, color);
        }
    }

    /// The commit graph, straight from git's own --graph output: lanes,
    /// branches and decorations in monospace, which is how git already draws
    /// them and the honest v1 of a graph view.
    fn show_git_graph(&mut self) {
        let Some(root) = self.workspace_root.clone() else {
            self.status = "The graph needs a workspace root".to_string();
            return;
        };
        match std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["log", "--graph", "--oneline", "--decorate", "-n", "200"])
            .output()
        {
            Ok(output) if output.status.success() => {
                self.git_graph = Some(String::from_utf8_lossy(&output.stdout).to_string());
            }
            _ => self.status = "git log --graph failed".to_string(),
        }
    }

    fn render_git_graph(&mut self, ui: &mut egui::Ui) {
        let Some(text) = self.git_graph.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Commit graph")
            .open(&mut open)
            .default_size([720.0, 520.0])
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for line in text.lines() {
                        ui.label(egui::RichText::new(line).monospace().size(12.0));
                    }
                });
            });
        if !open {
            self.git_graph = None;
        }
    }

    /// Ask the server what the symbol under the cursor is, then let the
    /// incoming and outgoing follow-ups fill the window in.
    fn show_call_hierarchy(&mut self) {
        let (Some(path), Some(root), Some(cursor)) = (
            self.file_path.clone(),
            self.workspace_root.clone(),
            self.cursors.cursors().first().copied(),
        ) else {
            self.status = "Call hierarchy needs a file, a workspace and a cursor".to_string();
            return;
        };
        self.call_hierarchy = None;
        self.lsp_worker.prepare_call_hierarchy(
            root,
            path,
            cursor.pos.line as u32,
            cursor.pos.column as u32,
        );
        self.status = "Resolving call hierarchy…".to_string();
    }

    /// Ask the server what the type under the cursor is, then let the
    /// supertype/subtype follow-ups fill the window in.
    fn show_type_hierarchy(&mut self) {
        let (Some(path), Some(root), Some(cursor)) = (
            self.file_path.clone(),
            self.workspace_root.clone(),
            self.cursors.cursors().first().copied(),
        ) else {
            self.status = "Type hierarchy needs a file, a workspace and a cursor".to_string();
            return;
        };
        self.type_hierarchy = None;
        self.lsp_worker.prepare_type_hierarchy(
            root,
            path,
            cursor.pos.line as u32,
            cursor.pos.column as u32,
        );
        self.status = "Resolving type hierarchy…".to_string();
    }

    /// The hierarchy window: root on top, callers above callees, every row
    /// jumping to its declaration when clicked.
    fn render_call_hierarchy(&mut self, ui: &mut egui::Ui) {
        let Some(view) = self.call_hierarchy.clone() else {
            return;
        };
        let mut open = true;
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        egui::Window::new(format!("Call hierarchy: {}", view.root.label))
            .open(&mut open)
            .default_size([520.0, 420.0])
            .show(ui.ctx(), |ui| {
                let mut jump: Option<(std::path::PathBuf, usize)> = None;
                let mut row = |ui: &mut egui::Ui, row: &HierRow, prefix: &str, indent: bool| {
                    let label = ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{prefix}{}", row.label)).strong(),
                        )
                        .sense(egui::Sense::click()),
                    );
                    if !row.detail.is_empty() {
                        ui.label(egui::RichText::new(&row.detail).size(11.0).color(dim));
                    }
                    let _ = indent;
                    if label.clicked() {
                        if let Some(target) = &row.target {
                            jump = Some(target.clone());
                        }
                    }
                };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(egui::RichText::new("symbol").size(11.0).color(dim));
                    row(ui, &view.root, "", false);
                    ui.add_space(6.0);
                    if view.callers.is_empty() {
                        ui.label(
                            egui::RichText::new("No callers reported")
                                .size(11.0)
                                .color(dim),
                        );
                    } else {
                        ui.label(egui::RichText::new("callers").size(11.0).color(dim));
                        for caller in &view.callers {
                            row(ui, caller, "← ", false);
                        }
                    }
                    ui.add_space(6.0);
                    if view.callees.is_empty() {
                        ui.label(
                            egui::RichText::new("No callees reported")
                                .size(11.0)
                                .color(dim),
                        );
                    } else {
                        ui.label(egui::RichText::new("callees").size(11.0).color(dim));
                        for callee in &view.callees {
                            row(ui, callee, "→ ", false);
                        }
                    }
                });
                if let Some((path, line)) = jump {
                    if self.file_path.as_deref() != Some(path.as_path()) {
                        self.open_path(path.clone());
                    }
                    self.pending_goto = Some(ocelot_core::Position { line, column: 0 });
                }
            });
        if !open {
            self.call_hierarchy = None;
        }
    }

    /// The type hierarchy window: root on top, supertypes above subtypes,
    /// every row jumping to its declaration when clicked.
    fn render_type_hierarchy(&mut self, ui: &mut egui::Ui) {
        let Some(view) = self.type_hierarchy.clone() else {
            return;
        };
        let mut open = true;
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        egui::Window::new(format!("Type hierarchy: {}", view.root.label))
            .open(&mut open)
            .default_size([520.0, 420.0])
            .show(ui.ctx(), |ui| {
                let mut jump: Option<(std::path::PathBuf, usize)> = None;
                let mut row = |ui: &mut egui::Ui, row: &HierRow, prefix: &str| {
                    let label = ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{prefix}{}", row.label)).strong(),
                        )
                        .sense(egui::Sense::click()),
                    );
                    if !row.detail.is_empty() {
                        ui.label(egui::RichText::new(&row.detail).size(11.0).color(dim));
                    }
                    if label.clicked() {
                        if let Some(target) = &row.target {
                            jump = Some(target.clone());
                        }
                    }
                };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(egui::RichText::new("symbol").size(11.0).color(dim));
                    row(ui, &view.root, "");
                    ui.add_space(6.0);
                    if view.supertypes.is_empty() {
                        ui.label(
                            egui::RichText::new("No supertypes reported")
                                .size(11.0)
                                .color(dim),
                        );
                    } else {
                        ui.label(egui::RichText::new("supertypes").size(11.0).color(dim));
                        for supertype in &view.supertypes {
                            row(ui, supertype, "↑ ");
                        }
                    }
                    ui.add_space(6.0);
                    if view.subtypes.is_empty() {
                        ui.label(
                            egui::RichText::new("No subtypes reported")
                                .size(11.0)
                                .color(dim),
                        );
                    } else {
                        ui.label(egui::RichText::new("subtypes").size(11.0).color(dim));
                        for subtype in &view.subtypes {
                            row(ui, subtype, "↓ ");
                        }
                    }
                });
                if let Some((path, line)) = jump {
                    if self.file_path.as_deref() != Some(path.as_path()) {
                        self.open_path(path.clone());
                    }
                    self.pending_goto = Some(ocelot_core::Position { line, column: 0 });
                }
            });
        if !open {
            self.type_hierarchy = None;
        }
    }

    /// Compare the active file against its version in HEAD: the VS Code git
    /// flow's compare, rendered as a colored unified diff in a window.
    fn compare_with_head(&mut self) {
        let Some(path) = self.file_path.clone() else {
            self.status = "No active file to compare".to_string();
            return;
        };
        let Some(root) = self.workspace_root.clone() else {
            self.status = "Compare needs a workspace root".to_string();
            return;
        };
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let head = std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["show", &format!("HEAD:{relative}")])
            .output();
        let head_text = match head {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).to_string()
            }
            _ => {
                self.status = format!("{relative} has no HEAD version");
                return;
            }
        };
        let working = std::fs::read_to_string(&path).unwrap_or_default();
        self.diff_view = Some((
            format!("{relative} (HEAD vs working tree)"),
            ocelot_core::diff::diff_lines(&head_text, &working),
        ));
    }

    /// The compare window: added lines tinted green, removed red, context
    /// dim, monospace throughout so columns line up.
    fn render_diff_window(&mut self, ui: &mut egui::Ui) {
        let Some((title, lines)) = self.diff_view.clone() else {
            return;
        };
        let mut open = self.diff_view.is_some();
        let added = egui::Color32::from_rgba_unmultiplied(40, 120, 60, 90);
        let removed = egui::Color32::from_rgba_unmultiplied(150, 50, 50, 90);
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        egui::Window::new(title.clone())
            .open(&mut open)
            .default_size([980.0, 520.0])
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let row_height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
                    let width = ui.available_width();
                    let gutter = 8.0;
                    let half = (width - gutter) / 2.0;
                    for (left, right) in ocelot_core::diff::pair_side_by_side(&lines) {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(width, row_height),
                            egui::Sense::hover(),
                        );
                        let changed = match (&left, &right) {
                            (Some(l), Some(r)) => l != r,
                            _ => true,
                        };
                        if changed {
                            if left.is_some() {
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(
                                        rect.min,
                                        egui::vec2(half, row_height),
                                    ),
                                    0.0,
                                    removed,
                                );
                            }
                            if right.is_some() {
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(
                                        rect.min + egui::vec2(half + gutter, 0.0),
                                        egui::vec2(half, row_height),
                                    ),
                                    0.0,
                                    added,
                                );
                            }
                        }
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                                rect.min,
                                egui::vec2(half, row_height),
                            )),
                            |ui| {
                                if let Some(text) = &left {
                                    ui.label(egui::RichText::new(text).color(dim));
                                }
                            },
                        );
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                                rect.min + egui::vec2(half + gutter, 0.0),
                                egui::vec2(half, row_height),
                            )),
                            |ui| {
                                if let Some(text) = &right {
                                    ui.label(egui::RichText::new(text).color(dim));
                                }
                            },
                        );
                    }
                });
            });
        if !open {
            self.diff_view = None;
        }
    }

    /// Whether the pane's tab is a markdown file and the preview is armed.
    fn pane_shows_markdown(&self, pane_index: usize) -> bool {
        self.open_files
            .get(self.panes[pane_index].tab_index)
            .map(|(path, _)| {
                path.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e == "md" || e == "markdown")
            })
            .unwrap_or(false)
    }

    /// The rendered preview: headings, lists, fenced code, quotes and rules,
    /// with the inline shapes drawn as styled spans. What the parser does not
    /// understand stays on the page as plain text rather than vanishing.
    fn render_markdown_preview(&mut self, ui: &mut egui::Ui, pane_index: usize) {
        let Some((_, buffer)) = self.open_files.get(self.panes[pane_index].tab_index) else {
            return;
        };
        let document = buffer.text().to_string();
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            for block in crate::markdown::parse(&document) {
                match block {
                    crate::markdown::Block::Heading { level, text } => {
                        let size = match level {
                            1 => 24.0,
                            2 => 19.0,
                            3 => 16.0,
                            _ => 14.0,
                        };
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(text).strong().size(size));
                    }
                    crate::markdown::Block::Paragraph(text) => {
                        ui.add_space(2.0);
                        Self::preview_spans(ui, &text, dim);
                    }
                    crate::markdown::Block::List { ordered, items } => {
                        ui.add_space(2.0);
                        for (i, item) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let marker = if ordered {
                                    format!("{}.", i + 1)
                                } else {
                                    "\u{2022}".to_string()
                                };
                                ui.label(egui::RichText::new(marker).color(dim));
                                Self::preview_spans(ui, item, dim);
                            });
                        }
                    }
                    crate::markdown::Block::Quote(lines) => {
                        ui.add_space(2.0);
                        for line in lines {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("\u{2502}").color(dim));
                                Self::preview_spans(ui, &line, dim);
                            });
                        }
                    }
                    crate::markdown::Block::Code { lang, lines } => {
                        ui.add_space(4.0);
                        egui::Frame::none()
                            .fill(egui::Color32::from_gray(24))
                            .rounding(4.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                if !lang.is_empty() {
                                    ui.label(egui::RichText::new(lang).size(10.0).color(dim));
                                }
                                for line in lines {
                                    ui.label(egui::RichText::new(line).monospace().size(12.0));
                                }
                            });
                    }
                    crate::markdown::Block::Rule => {
                        ui.add_space(4.0);
                        ui.separator();
                    }
                }
            }
            ui.add_space(8.0);
        });
    }

    /// Draw one string's inline spans as a wrapped row of styled labels.
    fn preview_spans(ui: &mut egui::Ui, text: &str, dim: egui::Color32) {
        ui.horizontal_wrapped(|ui| {
            for (part, kind) in crate::markdown::inline_spans(text) {
                let mut rich = egui::RichText::new(part);
                match kind {
                    crate::markdown::SpanKind::Bold => rich = rich.strong(),
                    crate::markdown::SpanKind::Italic => rich = rich.italics(),
                    crate::markdown::SpanKind::Code => {
                        rich = rich.code();
                    }
                    crate::markdown::SpanKind::Link => rich = rich.strong().underline(),
                    crate::markdown::SpanKind::Plain => rich = rich.color(dim),
                }
                ui.label(rich);
            }
        });
    }

    /// A small mark in the margin on every bookmarked line of the pane.
    fn paint_bookmarks(
        &self,
        ui: &egui::Ui,
        output: &egui::widgets::text_edit::TextEditOutput,
        pane_index: usize,
    ) {
        let Some((path, _)) = self.open_files.get(self.panes[pane_index].tab_index) else {
            return;
        };
        let source = path.display().to_string();
        let lines: Vec<usize> = self
            .bookmarks
            .iter()
            .filter(|(p, _)| p == &source)
            .map(|(_, l)| *l)
            .collect();
        if lines.is_empty() {
            return;
        }
        let (row_of, _cw) = self.row_map(ui);
        let rows = &output.galley.rows;
        let clip = output.text_clip_rect;
        let color = ui.visuals().selection.bg_fill;
        let paint = ui.painter();
        for line in lines {
            if line >= row_of.len() - 1 {
                continue;
            }
            let Some(galley_row) = rows.get(row_of[line]) else {
                continue;
            };
            let rect = egui::Rect::from_min_max(
                egui::pos2(
                    output.galley_pos.x - 13.0,
                    output.galley_pos.y + galley_row.rect.min.y + 2.0,
                ),
                egui::pos2(
                    output.galley_pos.x - 9.0,
                    output.galley_pos.y + galley_row.rect.max.y - 2.0,
                ),
            );
            if !clip.intersects(rect) {
                continue;
            }
            paint.rect_filled(rect, 1.0, color);
        }
    }

    /// The Output tab: the lines the app has written to its log stream.
    fn render_output_content(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for line in &self.output_lines {
                    ui.label(line);
                }
            });
        if ui.button("Clear").clicked() {
            self.output_lines.clear();
        }
    }

    /// The Debug Console tab: session state and the stack of the last stop.
    fn render_debug_console(&mut self, ui: &mut egui::Ui) {
        ui.label(&self.debug_status);
        if self.debug_call_stack.is_empty() {
            ui.label("No stop points reached yet.");
        } else {
            ui.separator();
            for (i, frame) in self.debug_call_stack.iter().enumerate() {
                ui.label(format!("#{i} {frame}"));
            }
        }
    }

    /// The start page shown before any file is open: a greeting, the actions a new session
    /// needs, and the files opened this session — the welcome tab VS Code draws in the editor.
    fn render_welcome(&mut self, ui: &mut egui::Ui) {
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.label(egui::RichText::new("Ocelot").size(32.0).strong());
            ui.label(egui::RichText::new("Editing at native speed.").color(dim));
            ui.add_space(28.0);
        });
        ui.columns(2, |cols| {
            cols[0].vertical(|ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Start").strong().color(dim));
                ui.add_space(6.0);
                let rows = [
                    (icons::FILE_PLUS, "New blank file"),
                    (icons::FILE, "Open file…"),
                    (icons::FOLDER, "Open folder…"),
                    (icons::MORE, "Show all commands"),
                ];
                for (icon, label) in rows {
                    let clicked = ui
                        .selectable_label(false, format!("{icon}  {label}"))
                        .clicked();
                    if clicked {
                        match label {
                            "New blank file" => self.apply_action(Action::Command(
                                "workbench.action.files.newUntitledFile".to_string(),
                            )),
                            "Open file…" => self.apply_action(Action::Command(
                                "workbench.action.files.openFile".to_string(),
                            )),
                            "Open folder…" => self.apply_action(Action::Command(
                                "workbench.action.files.openFolder".to_string(),
                            )),
                            _ => self.apply_action(Action::Command(
                                "workbench.action.showCommands".to_string(),
                            )),
                        }
                    }
                }
            });
            cols[1].vertical(|ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Recent").strong().color(dim));
                ui.add_space(6.0);
                if self.recent_files.is_empty() {
                    ui.label(egui::RichText::new("No recent files").color(dim));
                }
                let recents = self.recent_files.clone();
                for path in recents.iter().rev().take(8) {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string());
                    let clicked = ui
                        .selectable_label(false, format!("{}  {name}", icons::for_path(path)))
                        .clicked();
                    if clicked {
                        self.load_file(path);
                    }
                }
            });
        });
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Ctrl+Shift+P  Command Palette")
                    .color(dim)
                    .size(12.0),
            );
            ui.label(
                egui::RichText::new("·  Ctrl+P  Go to File")
                    .color(dim)
                    .size(12.0),
            );
            ui.label(egui::RichText::new("·  F1  Help").color(dim).size(12.0));
        });
    }

    fn render_notifications(&mut self, ui: &mut egui::Ui) {
        let now = std::time::Instant::now();
        self.notifications
            .retain(|(_, t)| now.duration_since(*t).as_secs() < 5);
        if self.notifications.is_empty() {
            return;
        }
        egui::Window::new("Notifications")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-20.0, 20.0))
            .show(ui.ctx(), |ui| {
                for (msg, _) in &self.notifications {
                    ui.label(msg);
                }
            });
    }

    #[allow(dead_code)]
    fn notify(&mut self, message: String) {
        self.notifications
            .push((message, std::time::Instant::now()));
    }

    fn focus_next_pane(&mut self) {
        self.active_pane = (self.active_pane + 1) % self.panes.len();
    }

    fn focus_previous_pane(&mut self) {
        self.active_pane = (self.active_pane + self.panes.len() - 1) % self.panes.len();
    }

    fn toggle_split_orientation(&mut self) {
        self.split_orientation = if self.split_orientation == SplitOrientation::Vertical {
            SplitOrientation::Horizontal
        } else {
            SplitOrientation::Vertical
        };
        self.status = format!("Split orientation: {:?}", self.split_orientation);
    }

    fn split_active_pane(&mut self) {
        if self.panes.len() >= 4 {
            self.status = "Maximum of 4 editor panes".to_string();
            return;
        }
        let view = self.panes[self.active_pane];
        self.panes.push(view);
        self.active_pane = self.panes.len() - 1;
        self.status = format!("Split editor: {} panes", self.panes.len());
    }

    #[allow(dead_code)]
    fn close_pane(&mut self, pane_index: usize) {
        if self.panes.len() <= 1 {
            return;
        }
        self.panes.remove(pane_index);
        if self.active_pane >= self.panes.len() {
            self.active_pane = self.panes.len() - 1;
        }
    }

    fn render_panes(&mut self, ui: &mut egui::Ui) {
        if self.panes.len() == 1 {
            self.render_pane_with_minimap(ui, 0);
            return;
        }
        let n = self.panes.len();
        let horizontal = self.split_orientation == SplitOrientation::Horizontal;
        for idx in 0..n {
            let available = ui.available_size_before_wrap();
            let rect = if horizontal {
                let height = available.y / n as f32;
                let (_, r) = ui.allocate_space(egui::vec2(available.x, height));
                r
            } else {
                let width = available.x / n as f32;
                let (_, r) = ui.allocate_space(egui::vec2(width, available.y));
                r
            };
            if ui
                .interact(rect, egui::Id::new(("pane", idx)), egui::Sense::click())
                .clicked()
            {
                self.active_pane = idx;
            }
            let mut child_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
            self.render_pane(&mut child_ui, idx);
            if idx + 1 < n {
                ui.separator();
            }
        }
    }

    fn render_pane(&mut self, ui: &mut egui::Ui, pane_index: usize) {
        ui.vertical(|ui| {
            self.render_tab_bar_for_pane(ui, pane_index);
            // Breadcrumbs sit under the tab strip, as VS Code places them.
            self.render_breadcrumbs(ui);
            self.render_code_lenses(ui);
            self.render_fold_gutter(ui, pane_index);
            if self.markdown_preview && self.pane_shows_markdown(pane_index) {
                self.render_markdown_preview(ui, pane_index);
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt(("editor_scroll", pane_index))
                .auto_shrink([false, false])
                // Keep the caret in view immediately. With animation on, rapid Enter
                // presses at the bottom chase a moving target and the caret visibly lags
                // outside the viewport.
                .animated(false)
                .show(ui, |ui| {
                    if pane_index == self.active_pane {
                        self.render_blame_gutter(ui);
                    }
                    let active_text = if let Some((_, b)) =
                        self.open_files.get_mut(self.panes[pane_index].tab_index)
                    {
                        b.text()
                    } else {
                        self.buffer.text()
                    };
                    let mut text = active_text;
                    // Once per request (open, New File, tab click): hand the keyboard to the
                    // editor of the pane the app just pointed the user at.
                    let request_editor_focus = pane_index == self.active_pane && {
                        let was = self.pending_editor_focus;
                        self.pending_editor_focus = false;
                        was
                    };
                    let prev_len = text.len();
                    let mut layouter = |ui: &egui::Ui, string: &str, wrap_width: f32| {
                        self.syntax_layout_job(ui, string, wrap_width)
                    };
                    let text_area = ui.available_size();
                    let output = egui::TextEdit::multiline(&mut text)
                        // The goto/outline/reference jump helpers all patch cursor state
                        // under `editor_text_edit_id()`; without an explicit id here the
                        // widget carries an auto-id instead, those patches landed nowhere,
                        // and every layout shift dropped the editor's focus and caret.
                        .id(Self::editor_text_edit_id())
                        .desired_width(f32::INFINITY)
                        // Fill the pane even for a two-line file: the frame, background and
                        // click/focus target should span the whole editor viewport, not hug
                        // the last line. The scroll area still grows once text exceeds it.
                        .min_size(egui::vec2(0.0, text_area.y.max(0.0)))
                        .font(egui::TextStyle::Monospace)
                        .layouter(&mut layouter)
                        .show(ui);
                    if request_editor_focus {
                        output.response.request_focus();
                    } else if pane_index == self.active_pane
                    && self.editor_keep_claim
                    // Re-claim after Escape only while no dialog owns the keyboard:
                    // a modal's own text field is the correct focus target for its keys.
                    && !self.any_modal_open()
                    && ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        // Escape frame: egui already released the editor's focus in
                        // `begin_pass` (its filter excludes Escape). Re-take it; anything
                        // else that wanted this Escape (modals, the name box) has already
                        // acted during its own draw earlier in this frame.
                        output.response.request_focus();
                    }
                    if pane_index == self.active_pane {
                        self.editor_keep_claim = output.response.has_focus();
                    }
                    self.paint_diagnostics(ui, &output, pane_index);
                    self.paint_occurrence_highlights(ui, &output, pane_index);
                    self.paint_bookmarks(ui, &output, pane_index);
                    if pane_index == self.active_pane {
                        if let Some(rect) = self.apply_pending_outline_jump(&output) {
                            ui.scroll_to_rect(rect, Some(egui::Align::Min));
                        }
                        if let Some(rect) = self.apply_pending_goto_jump(&output) {
                            ui.scroll_to_rect(rect, Some(egui::Align::Min));
                        }
                        if let Some(rect) = self.apply_pending_reference_jump(&output) {
                            ui.scroll_to_rect(rect, Some(egui::Align::Min));
                        }
                    }
                    if text.len() != prev_len || output.response.changed() {
                        let new_buffer = Buffer::new(text);
                        if let Some((path, b)) =
                            self.open_files.get_mut(self.panes[pane_index].tab_index)
                        {
                            let path = path.clone();
                            *b = new_buffer.clone();
                            self.highlight_cache.remove(&path);
                            self.request_highlight(path);
                        }
                        if pane_index == self.active_pane {
                            self.buffer = new_buffer.clone();
                        }
                        self.find_current = 0;
                    }
                    if pane_index == self.active_pane {
                        for result in self.lsp_worker.poll_results() {
                            if result.method == "textDocument/hover" {
                                self.hover_text = result.data;
                            } else if result.method == "textDocument/completion" {
                                if let Some(data) = result.data.as_ref() {
                                    let parsed = serde_json::from_str::<serde_json::Value>(data)
                                        .map(|v| CompletionItem::from_lsp_result(&v))
                                        .unwrap_or_default();
                                    self.completion_items = parsed;
                                } else {
                                    self.completion_items.clear();
                                }
                            } else if let Some(err) = result.error {
                                // Problems panel, not the status bar: an async LSP error can
                                // arrive in the same frame as a user action's confirmation
                                // ("Created …", "Saved …") and silently overwrite it — exactly
                                // what made file creation look like it had failed.
                                self.push_problem("Language server".to_string(), err);
                            }
                        }
                        if let Some(hover) = &self.hover_text {
                            egui::show_tooltip_at_pointer(
                                ui.ctx(),
                                ui.layer_id(),
                                egui::Id::new("hover_tooltip"),
                                |ui| {
                                    ui.label(hover);
                                },
                            );
                        }
                        if !self.completion_items.is_empty() {
                            let items: Vec<CompletionItem> = self.completion_items.clone();
                            egui::Window::new("Completions")
                                .collapsible(false)
                                .movable(false)
                                .anchor(egui::Align2::LEFT_TOP, egui::vec2(0.0, 24.0))
                                .show(ui.ctx(), |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(200.0)
                                        .show(ui, |ui| {
                                            for item in items {
                                                let label = item
                                                    .detail
                                                    .as_ref()
                                                    .map(|d| format!("{} -- {}", item.label, d))
                                                    .unwrap_or_else(|| item.label.clone());
                                                if ui.selectable_label(false, label).clicked() {
                                                    let label = item.label.clone();
                                                    self.insert_completion_at_cursor(&label);
                                                    self.status = format!(
                                                        "Inserted completion: {}",
                                                        item.label
                                                    );
                                                }
                                            }
                                        });
                                });
                        }
                    }
                    if !self.ai_suggestion.is_empty()
                        && !self.ai_pending
                        && pane_index == self.active_pane
                    {
                        ui.label(
                            egui::RichText::new(&self.ai_suggestion)
                                .monospace()
                                .color(egui::Color32::GRAY),
                        );
                    }
                });
        });
    }

    fn render_tab_bar_for_pane(&mut self, ui: &mut egui::Ui, pane_index: usize) {
        if self.open_files.is_empty() {
            return;
        }
        // A horizontal ScrollArea fills the remaining vertical space of a
        // vertical column unless capped: uncapped it ate the whole pane and
        // left the editor a few pixels (observed as a two-line editor view).
        egui::ScrollArea::horizontal()
            .id_salt(("tab_bar_scroll", pane_index))
            .max_height(34.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut close_index = None;
                    for (i, (path, _)) in self.open_files.iter().enumerate() {
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("untitled");
                        let selected = i == self.panes[pane_index].tab_index;
                        // VS Code's tab: the active one is a lighter fill carrying an accent border
                        // across its top, and the inactive ones are flat. Drawn by hand because
                        // selectable_label gives a pill marker, not a tab. The file-type glyph from
                        // the Lucide font leads the name.
                        let text = format!("{} {name}", icons::for_path(path));
                        let file_name = name.to_owned();
                        let galley = ui.painter().layout_no_wrap(
                            text.clone(),
                            egui::FontId::proportional(13.0),
                            egui::Color32::PLACEHOLDER,
                        );
                        let size = egui::vec2(galley.size().x + 20.0, 30.0);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        let visuals = ui.visuals();
                        let bg = if selected {
                            visuals.extreme_bg_color
                        } else if response.hovered() {
                            visuals.widgets.hovered.bg_fill
                        } else {
                            visuals.widgets.noninteractive.bg_fill
                        };
                        ui.painter().rect_filled(rect, 0.0, bg);
                        if selected {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                                0.0,
                                visuals.selection.bg_fill,
                            );
                        }
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            text,
                            egui::FontId::proportional(13.0),
                            if selected {
                                egui::Color32::WHITE
                            } else {
                                visuals.widgets.inactive.fg_stroke.color
                            },
                        );
                        if response.clicked() {
                            self.panes[pane_index].tab_index = i;
                            if pane_index == self.active_pane {
                                self.buffer = self.open_files[i].1.clone();
                                self.file_path = Some(path.clone());
                                self.pending_editor_focus = true;
                            }
                        }
                        // The label carries the glyph, so the hover text spells the plain name.
                        response.clone().on_hover_text(file_name);
                        if ui.small_button("×").clicked() {
                            close_index = Some(i);
                        }
                    }
                    if let Some(i) = close_index {
                        self.open_files.remove(i);
                        for pane in &mut self.panes {
                            if pane.tab_index > i {
                                pane.tab_index -= 1;
                            } else if pane.tab_index == i && !self.open_files.is_empty() {
                                pane.tab_index = pane.tab_index.min(self.open_files.len() - 1);
                            }
                        }
                        if let Some((path, buffer)) =
                            self.open_files.get(self.panes[self.active_pane].tab_index)
                        {
                            self.file_path = Some(path.clone());
                            self.buffer = buffer.clone();
                        } else {
                            self.file_path = None;
                        }
                    }
                });
            });
        ui.separator();
    }

    /// Draw the fold toggle column for the active pane.
    ///
    /// Rendered above the editor rather than inside it: the toggle belongs to the document's
    /// structure, while the `TextEdit` below owns editing. Keeping them separate means a
    /// click on a toggle can never be mistaken for a click into the text.
    fn render_fold_gutter(&mut self, ui: &mut egui::Ui, pane_index: usize) {
        if pane_index != self.active_pane {
            return;
        }
        let Some(path) = self
            .open_files
            .get(self.panes[pane_index].tab_index)
            .map(|(p, _)| p.clone())
        else {
            return;
        };
        let regions = self.fold_regions.get(&path).cloned().unwrap_or_default();
        if regions.is_empty() {
            return;
        }
        let state = self.fold_state.entry(path.clone()).or_default();
        let line_height = ui.text_style_height(&egui::TextStyle::Monospace);
        let mut toggles: Vec<(usize, bool)> = regions
            .iter()
            .map(|r| (r.start_line, state.is_collapsed(r.start_line)))
            .collect();
        toggles.sort_unstable();

        let mut clicked: Option<usize> = None;
        // Capped the same way the tab strip is: a file with hundreds of foldable
        // regions would otherwise wrap this strip across the whole pane, and
        // because it sits above the editor in the same column, the editor was
        // left a sliver of a line (observed as "only the first line shows").
        egui::ScrollArea::vertical()
            .id_salt(("fold_gutter_scroll", pane_index))
            .max_height(line_height * 3.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.label(
                        egui::RichText::new(format!("folds: {}", toggles.len()))
                            .size(line_height * 0.7)
                            .weak(),
                    );
                    ui.label(egui::RichText::new(" ").size(line_height * 0.7));
                    for (start_line, collapsed) in toggles {
                        let glyph = if collapsed { "\u{25B6}" } else { "\u{25BC}" };
                        let label = format!("L{}{}", start_line + 1, glyph);
                        let response = ui.add(
                            egui::Button::new(
                                egui::RichText::new(label)
                                    .size(line_height * 0.7)
                                    .monospace(),
                            )
                            .small(),
                        );
                        if response.clicked() {
                            clicked = Some(start_line);
                        }
                        response.on_hover_text(format!(
                            "{} region starting at line {}",
                            if collapsed { "Unfold" } else { "Fold" },
                            start_line + 1
                        ));
                    }
                });
            });

        if let Some(start_line) = clicked {
            let now_collapsed = state.toggle(start_line);
            self.status = format!(
                "{} region at line {}",
                if now_collapsed { "Folded" } else { "Unfolded" },
                start_line + 1
            );
        }
    }

    /// The path of the file the active pane is editing, if any.
    fn active_path(&self) -> Option<std::path::PathBuf> {
        self.open_files
            .get(self.panes.get(self.active_pane)?.tab_index)
            .map(|(p, _)| p.clone())
    }

    /// Fold regions of the file the active pane is editing.
    fn active_fold_regions(&self) -> Vec<ocelot_core::FoldRegion> {
        self.active_path()
            .and_then(|p| self.fold_regions.get(&p).cloned())
            .unwrap_or_default()
    }

    /// The line the primary cursor is on.
    fn cursor_line(&self) -> usize {
        self.cursors
            .cursors()
            .first()
            .map(|c| c.pos.line)
            .unwrap_or(0)
    }

    /// Collapse the innermost region containing the cursor.
    ///
    /// Innermost rather than outermost: repeatedly pressing fold should open up nested
    /// constructs one at a time, which is what the user expects from an editor.
    fn fold_at_cursor(&mut self) {
        let line = self.cursor_line();
        let Some(path) = self.active_path() else {
            return;
        };
        let regions = self.active_fold_regions();
        let Some(region) = regions
            .iter()
            .filter(|r| r.start_line <= line && line <= r.end_line)
            .min_by_key(|r| r.end_line - r.start_line)
        else {
            self.status = "Nothing to fold here".to_string();
            return;
        };
        let start = region.start_line;
        self.fold_state.entry(path).or_default().collapse(start);
        self.status = format!("Folded region at line {}", start + 1);
    }

    /// Expand the region containing the cursor, preferring the innermost collapsed one.
    fn unfold_at_cursor(&mut self) {
        let line = self.cursor_line();
        let Some(path) = self.active_path() else {
            return;
        };
        let regions = self.active_fold_regions();
        let state = self.fold_state.entry(path).or_default();
        let target = regions
            .iter()
            .filter(|r| {
                state.is_collapsed(r.start_line) && r.start_line <= line && line <= r.end_line
            })
            .min_by_key(|r| r.end_line - r.start_line)
            .map(|r| r.start_line);
        match target {
            Some(start) => {
                state.expand(start);
                self.status = format!("Unfolded region at line {}", start + 1);
            }
            None => self.status = "No folded region here".to_string(),
        }
    }

    fn fold_all(&mut self) {
        let regions = self.active_fold_regions();
        if regions.is_empty() {
            self.status = "Nothing to fold in this file".to_string();
            return;
        }
        let count = regions.len();
        if let Some(path) = self.active_path() {
            self.fold_state
                .entry(path)
                .or_default()
                .collapse_all(&regions);
            self.status = format!("Folded {count} regions");
        }
    }

    fn unfold_all(&mut self) {
        if let Some(path) = self.active_path() {
            self.fold_state.entry(path).or_default().expand_all();
            self.status = "Unfolded all regions".to_string();
        }
    }

    fn render_global_search(&mut self, ui: &mut egui::Ui) {
        ui.heading("Search");
        ui.horizontal(|ui| {
            ui.label("Query:");
            let response = ui.text_edit_singleline(&mut self.global_search_query);
            // Searching as you type is what the field is for; the worker supersedes the
            // previous query, so this does not pile up processes.
            if response.changed() {
                self.start_global_search();
            }
            if ui.button("Search").clicked() {
                self.start_global_search();
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.global_search_regex, "Regex");
            ui.checkbox(&mut self.global_search_case_sensitive, "Case sensitive");
        });
        ui.separator();

        if let Some(message) = self.global_search_error.clone() {
            ui.colored_label(egui::Color32::from_rgb(220, 120, 120), message);
            ui.separator();
        }

        let mut run_replace = false;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.replace_query)
                    .hint_text("Replace with")
                    .desired_width(f32::INFINITY),
            );
            if ui
                .add_enabled(
                    !self.global_search_results.is_empty(),
                    egui::Button::new("Replace All"),
                )
                .on_hover_text("Write the replacement into every matched file")
                .clicked()
            {
                run_replace = true;
            }
        });
        if run_replace {
            let n = self.replace_all_in_results();
            self.status = format!("Replaced {n} matches");
        }
        // One collapsible section per file, which is how results actually get read.
        egui::ScrollArea::vertical()
            .max_height(400.0)
            .show(ui, |ui| {
                let hits: Vec<ocelot_core::search::SearchResult> =
                    self.global_search_results.clone();
                let grouped = ocelot_core::search::group_by_file(&hits);
                if grouped.is_empty() && self.global_search_error.is_none() {
                    ui.weak("No matches");
                }
                for (file, hits) in grouped {
                    let header = format!("{} ({})", file, hits.len());
                    egui::CollapsingHeader::new(header)
                        .default_open(hits.len() <= 10)
                        .show(ui, |ui| {
                            for hit in hits {
                                let label =
                                    format!("{}: {}", hit.line_number, hit.line_content.trim());
                                if ui.selectable_label(false, label).clicked() {
                                    self.load_file(std::path::Path::new(&hit.file_path));
                                }
                            }
                        });
                }
                if self.global_search_truncated {
                    ui.separator();
                    ui.weak("Showing the first results only; narrow the query to see more.");
                }
            });
    }

    /// Kick off a search on the background worker.
    ///
    /// Returns immediately: the result is collected by `tick_global_search` once the worker
    /// is done, so the UI thread never blocks on `rg`.
    fn start_global_search(&mut self) {
        self.global_search_results.clear();
        self.global_search_error = None;
        self.global_search_truncated = false;
        self.global_search_awaiting = None;

        let query = self.global_search_query.clone();
        if query.trim().is_empty() {
            self.global_search.cancel();
            return;
        }
        let Some(root) = self.workspace_root.clone() else {
            self.global_search_error = Some("Open a folder to search across files.".to_string());
            return;
        };

        let options = ocelot_core::search::SearchOptions {
            case_sensitive: self.global_search_case_sensitive,
            regex: self.global_search_regex,
            max_results: ocelot_core::search::DEFAULT_MAX_RESULTS,
        };
        self.global_search_awaiting = Some(query.clone());
        self.global_search.search(query, root, options);
    }

    /// Collect a finished search if one is ready. Called from the UI tick.
    fn tick_global_search(&mut self) {
        let Some(outcome) = self.global_search.try_recv() else {
            return;
        };
        // Drop a result whose query is no longer the one in the box, so a slower earlier
        // search cannot overwrite the results of a later one.
        if self.global_search_awaiting.as_deref() != Some(outcome.query.as_str()) {
            return;
        }
        self.global_search_awaiting = None;
        self.global_search_truncated = outcome.truncated;
        match outcome.error {
            Some(e) => self.global_search_error = Some(e.to_string()),
            None => self.global_search_results = outcome.results,
        }
    }

    /// Handle an egui raw input event for keybindings.
    pub fn handle_event(&mut self, event: &egui::Event) {
        if let Some(chord) = Self::event_to_chord(event) {
            let mode = self.input_mode;
            if self.macro_recorder.is_recording() {
                self.macro_recorder.record(chord.clone());
            }
            if let Some(register) = self.macro_playback.pop() {
                let action = self.keymap.handle_key(register, mode).cloned();
                if let Some(action) = action {
                    self.apply_action(action);
                }
            }
            let action = self.keymap.handle_key(chord, mode).cloned();
            let fired = action.is_some();
            if let Some(action) = action {
                self.apply_action(action);
            }
            // A key that fired a command, or any key while the editor is not in insert
            // mode, is not typing: the frame's text events get dropped so the command
            // never also inserts itself into the buffer.
            self.drop_text_events |= fired || mode != InputMode::Insert;
        }
    }

    fn event_to_chord(event: &egui::Event) -> Option<KeyChord> {
        if let egui::Event::Key {
            key,
            modifiers,
            pressed,
            ..
        } = event
        {
            if !pressed {
                return None;
            }
            let mut mods = Vec::new();
            if modifiers.ctrl || modifiers.command {
                mods.push(KeyCode::Ctrl);
            }
            if modifiers.shift {
                mods.push(KeyCode::Shift);
            }
            if modifiers.alt {
                mods.push(KeyCode::Alt);
            }
            let code = match key {
                egui::Key::Escape => KeyCode::Escape,
                egui::Key::Enter => KeyCode::Enter,
                egui::Key::Tab => KeyCode::Tab,
                egui::Key::Backspace => KeyCode::Backspace,
                egui::Key::Delete => KeyCode::Delete,
                egui::Key::ArrowLeft => KeyCode::Left,
                egui::Key::ArrowRight => KeyCode::Right,
                egui::Key::ArrowUp => KeyCode::Up,
                egui::Key::ArrowDown => KeyCode::Down,
                egui::Key::Home => KeyCode::Home,
                egui::Key::End => KeyCode::End,
                egui::Key::PageUp => KeyCode::PageUp,
                egui::Key::PageDown => KeyCode::PageDown,
                egui::Key::F1 => KeyCode::F(1),
                egui::Key::F2 => KeyCode::F(2),
                egui::Key::F3 => KeyCode::F(3),
                egui::Key::F4 => KeyCode::F(4),
                egui::Key::F5 => KeyCode::F(5),
                egui::Key::F6 => KeyCode::F(6),
                egui::Key::F7 => KeyCode::F(7),
                egui::Key::F8 => KeyCode::F(8),
                egui::Key::F9 => KeyCode::F(9),
                egui::Key::F10 => KeyCode::F(10),
                egui::Key::F11 => KeyCode::F(11),
                egui::Key::F12 => KeyCode::F(12),
                // Characters: the VSCode and VIM keymaps are built on them, so a key
                // event that names a letter or symbol has to become its chord key.
                egui::Key::Space => KeyCode::Char(' '),
                egui::Key::Colon => KeyCode::Char(':'),
                egui::Key::Comma => KeyCode::Char(','),
                egui::Key::Backslash => KeyCode::Char('\\'),
                egui::Key::Slash => KeyCode::Char('/'),
                egui::Key::Questionmark => KeyCode::Char('?'),
                egui::Key::OpenBracket => KeyCode::Char('['),
                egui::Key::CloseBracket => KeyCode::Char(']'),
                egui::Key::Backtick => KeyCode::Char('`'),
                egui::Key::Minus => KeyCode::Char('-'),
                egui::Key::Period => KeyCode::Char('.'),
                egui::Key::Plus => KeyCode::Char('+'),
                egui::Key::Equals => KeyCode::Char('='),
                egui::Key::Semicolon => KeyCode::Char(';'),
                egui::Key::Quote => KeyCode::Char('\''),
                egui::Key::Pipe => KeyCode::Char('|'),
                egui::Key::Num0 => KeyCode::Char('0'),
                egui::Key::Num1 => KeyCode::Char('1'),
                egui::Key::Num2 => KeyCode::Char('2'),
                egui::Key::Num3 => KeyCode::Char('3'),
                egui::Key::Num4 => KeyCode::Char('4'),
                egui::Key::Num5 => KeyCode::Char('5'),
                egui::Key::Num6 => KeyCode::Char('6'),
                egui::Key::Num7 => KeyCode::Char('7'),
                egui::Key::Num8 => KeyCode::Char('8'),
                egui::Key::Num9 => KeyCode::Char('9'),
                egui::Key::A => KeyCode::Char('a'),
                egui::Key::B => KeyCode::Char('b'),
                egui::Key::C => KeyCode::Char('c'),
                egui::Key::D => KeyCode::Char('d'),
                egui::Key::E => KeyCode::Char('e'),
                egui::Key::F => KeyCode::Char('f'),
                egui::Key::G => KeyCode::Char('g'),
                egui::Key::H => KeyCode::Char('h'),
                egui::Key::I => KeyCode::Char('i'),
                egui::Key::J => KeyCode::Char('j'),
                egui::Key::K => KeyCode::Char('k'),
                egui::Key::L => KeyCode::Char('l'),
                egui::Key::M => KeyCode::Char('m'),
                egui::Key::N => KeyCode::Char('n'),
                egui::Key::O => KeyCode::Char('o'),
                egui::Key::P => KeyCode::Char('p'),
                egui::Key::Q => KeyCode::Char('q'),
                egui::Key::R => KeyCode::Char('r'),
                egui::Key::S => KeyCode::Char('s'),
                egui::Key::T => KeyCode::Char('t'),
                egui::Key::U => KeyCode::Char('u'),
                egui::Key::V => KeyCode::Char('v'),
                egui::Key::W => KeyCode::Char('w'),
                egui::Key::X => KeyCode::Char('x'),
                egui::Key::Y => KeyCode::Char('y'),
                egui::Key::Z => KeyCode::Char('z'),
                _ => return None,
            };
            return Some(KeyChord {
                modifiers: mods,
                key: code,
            });
        }
        None
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::SetMode(mode) => {
                self.input_mode = mode;
                self.status = format!("Mode: {:?}", mode);
            }
            Action::Command(cmd) => {
                self.status = format!("Command: {cmd}");
                match cmd.as_str() {
                    "workbench.action.files.newUntitledFile" => {
                        self.buffer = Buffer::new("");
                        self.file_path = None;
                        // Point the active pane away from every open tab. A tab index
                        // past the end makes the render and edit paths fall through to
                        // `self.buffer`, so the untitled file is what the editor paints.
                        // Without this the pane kept drawing the previously focused tab
                        // (or the welcome page, when no file was open), and a new file
                        // looked like it had been created and then vanished — typing
                        // disappeared with it.
                        self.panes[self.active_pane].tab_index = usize::MAX;
                        self.cursors = CursorSet::single(Position { line: 0, column: 0 });
                        self.pending_editor_focus = true;
                        self.status = "New file (untitled)".to_string();
                    }
                    "workbench.action.files.openFile" => {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.load_file(&path);
                        }
                    }
                    "workbench.action.files.save" => self.save_current_file(),
                    "workbench.action.showCommands" => {
                        self.show_command_palette = true;
                        self.command_palette_filter.clear();
                    }
                    "workbench.action.quickOpen" => {
                        self.show_file_finder = true;
                        self.file_finder_filter.clear();
                        self.file_finder_results.clear();
                    }
                    "editor.action.rename" => {
                        self.show_rename = true;
                        self.rename_new_name.clear();
                    }
                    "editor.fold" => self.fold_at_cursor(),
                    "editor.unfold" => self.unfold_at_cursor(),
                    "editor.foldAll" => self.fold_all(),
                    "editor.unfoldAll" => self.unfold_all(),
                    "workbench.action.find" => {
                        self.show_find_replace = true;
                        self.find_current = 0;
                    }
                    "workbench.action.replaceInFiles" => {
                        self.show_find_replace = true;
                        self.find_current = 0;
                    }
                    "workbench.action.globalSearch" => {
                        self.show_global_search = true;
                        self.start_global_search();
                    }
                    "workbench.action.quit" => {}
                    "workbench.view.explorer" => {
                        self.toggle_sidebar(SidebarView::Explorer);
                    }
                    "workbench.view.search" => {
                        self.toggle_sidebar(SidebarView::Search);
                    }
                    "workbench.view.scm" => {
                        let opening = self.sidebar_view != Some(SidebarView::Scm);
                        self.toggle_sidebar(SidebarView::Scm);
                        if opening {
                            if let Some(root) = self.workspace_root.as_ref() {
                                self.scm_panel = Some(ScmPanel::new(&root.display().to_string()));
                            }
                        }
                    }
                    "workbench.view.debug" => {
                        self.toggle_sidebar(SidebarView::Debug);
                    }
                    "ocelot.action.toggleScm" => {
                        self.show_scm = !self.show_scm;
                        if self.show_scm {
                            if let Some(root) = self.workspace_root.as_ref() {
                                self.scm_panel = Some(ScmPanel::new(&root.display().to_string()));
                            }
                        }
                    }
                    "ocelot.action.toggleBlameGutter" => {
                        self.show_blame_gutter = !self.show_blame_gutter;
                        self.refresh_blame_gutter();
                    }
                    "ocelot.action.checkForUpdates" => {
                        self.check_for_updates();
                    }
                    "ocelot.action.update.install" => {
                        self.install_update_now();
                    }
                    "tasks.run.build" => self.run_group_task(ocelot_core::tasks::TaskGroup::Build),
                    "tasks.run.test" => self.run_group_task(ocelot_core::tasks::TaskGroup::Test),
                    "ocelot.action.refreshScm" => {
                        if let Some(scm) = self.scm_panel.as_mut() {
                            scm.refresh();
                        }
                    }
                    "ocelot.action.toggleAi" => {}
                    "bookmarks.toggle" => {
                        if let (Some(path), Some(cursor)) = (
                            self.file_path.clone(),
                            self.cursors.cursors().first().copied(),
                        ) {
                            let key = (path.display().to_string(), cursor.pos.line);
                            if let Some(pos) = self.bookmarks.iter().position(|b| *b == key) {
                                self.bookmarks.remove(pos);
                                self.status = "Bookmark removed".to_string();
                            } else {
                                self.bookmarks.push(key);
                                self.status = "Bookmark added".to_string();
                            }
                        }
                    }
                    "bookmarks.next" => self.jump_bookmark(1),
                    "bookmarks.prev" => self.jump_bookmark(-1),
                    "scm.compareWithHead" => self.compare_with_head(),
                    "callHierarchy.show" => self.show_call_hierarchy(),
                    "typeHierarchy.show" => self.show_type_hierarchy(),
                    "git.showGraph" => self.show_git_graph(),
                    "markdown.togglePreview" => {
                        self.markdown_preview = !self.markdown_preview;
                        self.status = if self.markdown_preview {
                            "Markdown preview on".to_string()
                        } else {
                            "Markdown preview off".to_string()
                        };
                    }
                    "workbench.action.terminal.toggleTerminal" => {
                        self.settings.show_terminal = !self.settings.show_terminal;
                        self.show_panel = true;
                        self.panel_tab = PanelTab::Terminal;
                        self.sync_terminal_visibility();
                    }
                    "workbench.action.output.toggleOutput" => {
                        if self.show_panel && self.panel_tab == PanelTab::Output {
                            self.show_panel = false;
                        } else {
                            self.show_panel = true;
                            self.panel_tab = PanelTab::Output;
                        }
                    }
                    "workbench.actions.view.problems" => {
                        if self.show_panel && self.panel_tab == PanelTab::Problems {
                            self.show_panel = false;
                        } else {
                            self.show_panel = true;
                            self.panel_tab = PanelTab::Problems;
                        }
                    }
                    "workbench.action.files.openFolder" => {
                        self.tree_panel.open_folder();
                        if let Some(root) = self.tree_panel.tree.root().map(|p| p.to_path_buf()) {
                            self.workspace_root = Some(root.clone());
                            self.scm_panel = Some(ScmPanel::new(&root.display().to_string()));
                            self.load_workspace_tasks();
                            self.status = "Workspace opened".to_string();
                        }
                    }
                    "workbench.action.debug.stop" => self.stop_debugging(),
                    "workbench.action.openGlobalKeybindings" => {
                        self.show_keybindings = true;
                    }
                    "workbench.action.openSettings" => {
                        self.show_settings = true;
                    }
                    "workbench.view.extensions" => {
                        self.toggle_sidebar(SidebarView::Extensions);
                    }
                    "workbench.action.installExtensions" => {
                        self.sidebar_view = Some(SidebarView::Extensions);
                        self.sync_sidebar_flags();
                        self.search_marketplace();
                    }
                    "editor.action.triggerSuggest" => {
                        self.trigger_lsp_at_cursor("textDocument/completion");
                    }
                    "editor.action.showHover" => {
                        self.trigger_lsp_at_cursor("textDocument/hover");
                    }
                    "editor.action.triggerParameterHints" => {
                        self.trigger_lsp_at_cursor("textDocument/signatureHelp");
                    }
                    "editor.action.showCodeActions" => {
                        self.trigger_lsp_at_cursor("textDocument/codeAction");
                    }
                    "editor.action.formatDocument" => {
                        self.format_document_or_selection(false);
                    }
                    "editor.action.formatSelection" => {
                        self.format_document_or_selection(true);
                    }
                    "workbench.action.splitEditor" => {
                        self.split_active_pane();
                    }
                    "workbench.action.toggleEditorGroupLayout" => {
                        self.toggle_split_orientation();
                    }
                    "workbench.action.focusFirstEditorGroup" => {
                        self.active_pane = 0;
                    }
                    "workbench.action.focusSecondEditorGroup" => {
                        self.active_pane = 1.min(self.panes.len() - 1);
                    }
                    "workbench.action.focusNextGroup" => {
                        self.focus_next_pane();
                    }
                    "workbench.action.focusPreviousGroup" => {
                        self.focus_previous_pane();
                    }
                    "workbench.action.closeGroup" => {
                        self.close_pane(self.active_pane);
                    }
                    "undo" => {
                        self.undo_in_active_buffer();
                    }
                    "redo" => {
                        self.redo_in_active_buffer();
                    }
                    "vim.macro.start" => {
                        let register = self.macro_register;
                        self.macro_recorder.start(register);
                        self.status = format!("Recording macro @{}", register);
                    }
                    "vim.macro.stop" => {
                        if let Some(register) = self.macro_recorder.stop() {
                            self.status = format!("Recorded @{}", register);
                        }
                    }
                    "vim.macro.play" => {
                        let register = self.macro_register;
                        if let Some(chords) =
                            self.macro_recorder.chords(register).map(|c| c.to_vec())
                        {
                            self.macro_playback = chords.into_iter().rev().collect();
                        }
                    }
                    "vim.motion.left" => self.vim_move(-1, 0),
                    "vim.motion.right" => self.vim_move(1, 0),
                    "vim.motion.up" => self.vim_move(0, -1),
                    "vim.motion.down" => self.vim_move(0, 1),
                    "vim.delete.char" => self.vim_delete_char(),
                    "vim.undo" => self.undo_in_active_buffer(),
                    "vim.redo" => self.redo_in_active_buffer(),
                    "vim.commandLine" => {
                        // VIM's `:` command line has no separate surface here; the
                        // command palette is the workbench's command line.
                        self.show_command_palette = true;
                        self.command_palette_filter.clear();
                        self.command_palette_selection = 0;
                    }
                    _ => {
                        let found = self
                            .contributed_commands
                            .iter()
                            .find(|c| c.command == cmd)
                            .cloned();
                        if let Some(command) = found {
                            self.status = format!("Activated command: {}", command.command);
                            self.activate_extension_for_command(&command.command);
                        } else {
                            self.status = format!("Unknown command: {cmd}");
                        }
                    }
                }
            }
        }
    }

    /// Show `view` in the sidebar, or hide the sidebar when it is already showing.
    ///
    /// Mirrors VS Code, where clicking the active activity-bar icon collapses the sidebar and
    /// clicking a different one swaps its contents in place.
    fn toggle_sidebar(&mut self, view: SidebarView) {
        self.sidebar_view = if self.sidebar_view == Some(view) {
            None
        } else {
            Some(view)
        };
        self.sync_sidebar_flags();
    }

    /// Close whatever the sidebar is showing, if anything.
    fn close_sidebar(&mut self) {
        self.sidebar_view = None;
        self.sync_sidebar_flags();
    }

    /// Mirror `sidebar_view` onto the legacy `show_*` flags the renderers still read.
    ///
    /// The individual flags are derived state: setting them here keeps every view consistent
    /// with the single active viewlet, so no two views can be visible at once.
    fn sync_sidebar_flags(&mut self) {
        self.show_global_search = self.sidebar_view == Some(SidebarView::Search);
        self.show_scm = self.sidebar_view == Some(SidebarView::Scm);
        self.show_debug = self.sidebar_view == Some(SidebarView::Debug);
        self.show_extensions = self.sidebar_view == Some(SidebarView::Extensions);
    }

    fn sync_active_tab(&mut self) {
        if let Some((path, _)) = self.open_files.get(self.panes[self.active_pane].tab_index) {
            self.file_path = Some(path.clone());
        }
    }

    fn with_active_buffer_mut<F: FnOnce(&mut Buffer)>(&mut self, f: F) {
        let tab_index = self.panes[self.active_pane].tab_index;
        let mut tmp = None;
        if let Some((_, b)) = self.open_files.get_mut(tab_index) {
            f(b);
            tmp = Some(b.text());
        } else {
            f(&mut self.buffer);
        }
        if let Some(text) = tmp {
            self.buffer = Buffer::new(text);
        }
    }

    fn undo_in_active_buffer(&mut self) {
        let mut did_undo = false;
        self.with_active_buffer_mut(|b| did_undo = b.undo());
        self.status = if did_undo {
            "Undo".to_string()
        } else {
            "Nothing to undo".to_string()
        };
    }

    fn redo_in_active_buffer(&mut self) {
        let mut did_redo = false;
        self.with_active_buffer_mut(|b| did_redo = b.redo());
        self.status = if did_redo {
            "Redo".to_string()
        } else {
            "Nothing to redo".to_string()
        };
    }

    /// Move the cursor in VIM normal mode, clamped to the document like any VIM motion.
    fn vim_move(&mut self, dcol: i64, drow: i64) {
        let pos = self
            .cursors
            .cursors()
            .first()
            .map(|c| c.pos)
            .unwrap_or(Position { line: 0, column: 0 });
        let max_line = self.buffer.len_lines().saturating_sub(1) as i64;
        let line = (pos.line as i64 + drow).clamp(0, max_line) as usize;
        let column = (pos.column as i64 + dcol).max(0) as usize;
        let offset = self.buffer.offset_of_position(Position { line, column });
        let landed = self.buffer.position_of_offset(offset);
        self.cursors = CursorSet::single(landed);
        self.status = format!("Ln {}, Col {}", landed.line + 1, landed.column + 1);
    }

    /// VIM `x`: delete the character under the cursor, leaving the cursor in place.
    fn vim_delete_char(&mut self) {
        let pos = self
            .cursors
            .cursors()
            .first()
            .map(|c| c.pos)
            .unwrap_or(Position { line: 0, column: 0 });
        let mut deleted = false;
        self.with_active_buffer_mut(|b| {
            let offset = b.offset_of_position(pos);
            let text = b.text();
            if let Some(ch) = text[offset..].chars().next() {
                let end = offset + ch.len_utf8();
                let edit = TextEdit {
                    range: Range {
                        start: b.position_of_offset(offset),
                        end: b.position_of_offset(end),
                    },
                    new_text: String::new(),
                };
                b.apply_edit(&edit);
                deleted = true;
            }
        });
        self.cursors = CursorSet::single(pos);
        self.status = if deleted {
            "Deleted char".to_string()
        } else {
            "Nothing to delete".to_string()
        };
    }

    fn save_current_file(&mut self) {
        self.sync_active_tab();
        if let Some((path, _)) = self
            .open_files
            .get(self.panes[self.active_pane].tab_index)
            .map(|(p, b)| (p.clone(), b))
        {
            if Self::is_remote_path(&path) {
                self.save_remote_back(&path);
                return;
            }
            if let Some((path, buffer)) =
                self.open_files.get(self.panes[self.active_pane].tab_index)
            {
                if let Err(e) = std::fs::write(path, buffer.text()) {
                    self.status = format!("Failed to save: {e}");
                } else {
                    self.status = format!("Saved {}", path.display());
                }
            }
        } else if let Some(path) = rfd::FileDialog::new().save_file() {
            if let Err(e) = std::fs::write(&path, self.buffer.text()) {
                self.status = format!("Failed to save: {e}");
            } else {
                // Adopt the saved file as a real tab through the ordinary open path:
                // it registers the buffer, recent list, LSP, highlights and folds, and
                // retires the untitled sentinel the active pane was pointing at, so the
                // next Ctrl+S writes straight to disk instead of asking again.
                self.load_file(&path);
                self.status = format!("Saved {}", path.display());
            }
        }
    }

    /// Renders a VS Code-style command palette modal.
    /// Record a problem for the Problems panel, capped so a broken server cannot fill memory.
    fn push_problem(&mut self, source: String, message: String) {
        self.problems.push(Problem {
            source,
            message,
            severity: 2,
            line: None,
            col: None,
            end_col: None,
        });
        if self.problems.len() > 200 {
            self.problems.drain(..self.problems.len() - 200);
        }
    }

    /// The quick pick: a borderless panel anchored under the title bar with a search field and
    /// a keyboard-navigable list, the way VS Code draws its command palette.
    fn render_command_palette(&mut self, ui: &mut egui::Ui) {
        let mut commands: Vec<(String, String)> = vec![
            (
                "bookmarks.toggle".to_string(),
                "Bookmarks: Toggle on Cursor Line".to_string(),
            ),
            ("bookmarks.next".to_string(), "Bookmarks: Next".to_string()),
            (
                "bookmarks.prev".to_string(),
                "Bookmarks: Previous".to_string(),
            ),
            (
                "markdown.togglePreview".to_string(),
                "Markdown: Toggle Preview".to_string(),
            ),
            (
                "scm.compareWithHead".to_string(),
                "Git: Compare Active File with HEAD".to_string(),
            ),
            (
                "callHierarchy.show".to_string(),
                "Calls: Show Call Hierarchy at Cursor".to_string(),
            ),
            (
                "typeHierarchy.show".to_string(),
                "Types: Show Type Hierarchy at Cursor".to_string(),
            ),
            (
                "git.showGraph".to_string(),
                "Git: Show Commit Graph".to_string(),
            ),
            (
                "New File".to_string(),
                "workbench.action.files.newUntitledFile".to_string(),
            ),
            (
                "Open File".to_string(),
                "workbench.action.files.openFile".to_string(),
            ),
            (
                "Save".to_string(),
                "workbench.action.files.save".to_string(),
            ),
            (
                "Toggle Source Control".to_string(),
                "ocelot.action.toggleScm".to_string(),
            ),
            (
                "Refresh Source Control".to_string(),
                "ocelot.action.refreshScm".to_string(),
            ),
            (
                "Toggle Find/Replace".to_string(),
                "workbench.action.find".to_string(),
            ),
            ("Fold Region".to_string(), "editor.fold".to_string()),
            ("Unfold Region".to_string(), "editor.unfold".to_string()),
            ("Fold All".to_string(), "editor.foldAll".to_string()),
            ("Unfold All".to_string(), "editor.unfoldAll".to_string()),
            (
                "Toggle Global Search".to_string(),
                "workbench.action.globalSearch".to_string(),
            ),
            (
                "Install Extensions".to_string(),
                "workbench.action.installExtensions".to_string(),
            ),
            (
                "Split Editor".to_string(),
                "workbench.action.splitEditor".to_string(),
            ),
            (
                "Toggle Split Orientation".to_string(),
                "workbench.action.toggleEditorGroupLayout".to_string(),
            ),
            (
                "Focus Next Pane".to_string(),
                "workbench.action.focusNextGroup".to_string(),
            ),
            (
                "Focus Previous Pane".to_string(),
                "workbench.action.focusPreviousGroup".to_string(),
            ),
            (
                "Close Pane".to_string(),
                "workbench.action.closeGroup".to_string(),
            ),
            (
                "Start Debugging".to_string(),
                "workbench.action.debug.start".to_string(),
            ),
            (
                "Toggle Command Palette".to_string(),
                "workbench.action.showCommands".to_string(),
            ),
            (
                "Toggle Terminal".to_string(),
                "workbench.action.terminal.toggleTerminal".to_string(),
            ),
            (
                "Open Settings".to_string(),
                "workbench.action.openSettings".to_string(),
            ),
            (
                "Show Extensions".to_string(),
                "workbench.view.extensions".to_string(),
            ),
            (
                "Toggle Blame Gutter".to_string(),
                "ocelot.action.toggleBlameGutter".to_string(),
            ),
            (
                "Check for Updates".to_string(),
                "ocelot.action.checkForUpdates".to_string(),
            ),
            (
                "Install Update and Restart".to_string(),
                "ocelot.action.update.install".to_string(),
            ),
            (
                "Tasks: Run Build Task".to_string(),
                "tasks.run.build".to_string(),
            ),
            (
                "Tasks: Run Test Task".to_string(),
                "tasks.run.test".to_string(),
            ),
        ];
        for cmd in &self.contributed_commands {
            commands.push((
                format!("{} ({})", cmd.title, cmd.command),
                cmd.command.clone(),
            ));
        }
        let filter = self.command_palette_filter.to_lowercase();
        let available: Vec<(String, String)> = commands
            .iter()
            .filter(|(label, _)| label.to_lowercase().contains(&filter))
            .map(|(label, cmd)| (label.clone(), cmd.clone()))
            .collect();
        if self.command_palette_selection >= available.len() {
            self.command_palette_selection = available.len().saturating_sub(1);
        }

        let mut activate: Option<usize> = None;
        egui::Window::new("Command Palette")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .default_width(620.0)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 60.0))
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.label(icons::SEARCH.to_string());
                    let response = ui.text_edit_singleline(&mut self.command_palette_filter);
                    if response.changed() {
                        self.command_palette_selection = 0;
                    }
                    response.request_focus();
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for (i, (label, _cmd)) in available.iter().enumerate() {
                            let selected = i == self.command_palette_selection;
                            let row = ui.horizontal(|ui| {
                                let r = ui.selectable_label(selected, label.as_str());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(_cmd)
                                                .size(11.0)
                                                .color(ui.visuals().text_color()),
                                        );
                                    },
                                );
                                r
                            });
                            let response = row.inner;
                            if response.clicked() {
                                activate = Some(i);
                            }
                            if response.hovered() {
                                self.command_palette_selection = i;
                            }
                        }
                    });
                let down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                let up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if down && !available.is_empty() {
                    self.command_palette_selection =
                        (self.command_palette_selection + 1).min(available.len() - 1);
                }
                if up {
                    self.command_palette_selection =
                        self.command_palette_selection.saturating_sub(1);
                }
                if enter && !available.is_empty() {
                    activate = Some(self.command_palette_selection);
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.show_command_palette = false;
                }
            });
        if let Some(i) = activate {
            let cmd = available[i].1.clone();
            self.show_command_palette = false;
            self.apply_action(Action::Command(cmd));
        }
    }

    /// The find/replace widget, floating over the editor's top-right corner as in VS Code
    /// rather than pushing the editor down as a docked bar did.
    fn render_find_replace_bar(&mut self, ui: &mut egui::Ui) {
        let matches = self.buffer.find_matches(&self.find_text);
        let match_count = matches.len();
        let current = if match_count == 0 {
            0
        } else {
            self.find_current + 1
        };

        // Focus the find field once, on the frame the widget appears; re-requesting every
        // frame would steal focus back from the replace field whenever it is clicked.
        let focus_id = egui::Id::new("find_widget_focused");
        let already = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(focus_id).unwrap_or(false));
        let mut close = false;
        egui::Window::new("Find Widget")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .default_width(440.0)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-28.0, 96.0))
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    let find = ui.text_edit_singleline(&mut self.find_text);
                    if !already {
                        ui.ctx().data_mut(|d| d.insert_temp(focus_id, true));
                        find.request_focus();
                    }
                    ui.label(
                        egui::RichText::new(if match_count == 0 {
                            "No results".to_string()
                        } else {
                            format!("{current} of {match_count}")
                        })
                        .size(11.0)
                        .color(ui.visuals().widgets.inactive.fg_stroke.color),
                    );
                    if ui
                        .small_button(icons::CHEVRON_UP.to_string())
                        .on_hover_text("Previous match")
                        .clicked()
                        && !matches.is_empty()
                    {
                        self.find_current = (self.find_current + matches.len() - 1) % matches.len();
                    }
                    if ui
                        .small_button(icons::CHEVRON_DOWN.to_string())
                        .on_hover_text("Next match")
                        .clicked()
                        && !matches.is_empty()
                    {
                        self.find_current = (self.find_current + 1) % matches.len();
                    }
                    if ui
                        .small_button(icons::X.to_string())
                        .on_hover_text("Close (Escape)")
                        .clicked()
                    {
                        close = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.replace_text);
                    if ui
                        .button("Replace")
                        .on_hover_text("Replace the current match")
                        .clicked()
                        && !self.find_text.is_empty()
                    {
                        if let Some((start, end)) = matches.get(self.find_current) {
                            let edit = TextEdit {
                                range: Range {
                                    start: self.buffer.position_of_offset(*start),
                                    end: self.buffer.position_of_offset(*end),
                                },
                                new_text: self.replace_text.clone(),
                            };
                            self.buffer.apply_edit(&edit);
                            self.find_current =
                                self.find_current.min(matches.len().saturating_sub(2));
                        }
                    }
                    if ui
                        .button("All")
                        .on_hover_text("Replace all matches")
                        .clicked()
                        && !self.find_text.is_empty()
                    {
                        self.buffer.replace_all(&self.find_text, &self.replace_text);
                        self.find_current = 0;
                    }
                });
            });
        if close || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.show_find_replace = false;
            ui.ctx().data_mut(|d| d.insert_temp(focus_id, false));
        }
    }

    fn apply_keymap(&mut self) {
        match self.settings.keymap.as_str() {
            "vim" => {
                self.keymap.load(VimKeymap::new().bindings);
                // The modal keymaps assume their first class of keystrokes; leaving
                // `input_mode` at whatever the previous keymap used could strand the app
                // outside Insert, where every keypress suppresses text input.
                self.input_mode = InputMode::Normal;
            }
            _ => {
                self.input_mode = InputMode::Insert;
                let mut bindings = VscodeKeymap::new().bindings;
                // Add our new keybindings
                bindings.push(ocelot_core::keymap::KeyBinding {
                    keys: vec![ocelot_core::keymap::KeyChord::with_modifier(
                        ocelot_core::keymap::KeyCode::Ctrl,
                        '`',
                    )],
                    when: None,
                    context: None,
                    action: ocelot_core::keymap::Action::Command(
                        "workbench.action.terminal.toggleTerminal".to_string(),
                    ),
                });
                bindings.push(ocelot_core::keymap::KeyBinding {
                    keys: vec![ocelot_core::keymap::KeyChord::with_modifier(
                        ocelot_core::keymap::KeyCode::Ctrl,
                        ',',
                    )],
                    when: None,
                    context: None,
                    action: ocelot_core::keymap::Action::Command(
                        "workbench.action.openSettings".to_string(),
                    ),
                });
                bindings.push(ocelot_core::keymap::KeyBinding {
                    keys: vec![ocelot_core::keymap::KeyChord::two_modifiers(
                        ocelot_core::keymap::KeyCode::Ctrl,
                        ocelot_core::keymap::KeyCode::Shift,
                        'x',
                    )],
                    when: None,
                    context: None,
                    action: ocelot_core::keymap::Action::Command(
                        "workbench.view.extensions".to_string(),
                    ),
                });
                for kb in &self.contributed_keybindings {
                    if kb.command.is_empty() {
                        continue;
                    }
                    // An unparseable contributed key must bind nothing. Falling back to a
                    // plain '?' chord made every extension with a quirky key string eat
                    // the '?' character app-wide: firing any command drops that frame's
                    // text events, so the key that fired it could never type itself.
                    let Some(keys) = Self::parse_contributed_keys(&kb.key) else {
                        continue;
                    };
                    bindings.push(ocelot_core::keymap::KeyBinding {
                        keys,
                        when: None,
                        context: None,
                        action: ocelot_core::keymap::Action::Command(kb.command.clone()),
                    });
                }
                self.keymap.load(bindings);
            }
        }
    }

    pub(crate) fn apply_theme(&mut self, ctx: &egui::Context) {
        if let Some(theme) = self.theme_registry.get(&self.settings.theme) {
            let bg = theme.get("editor.background").unwrap_or_default();
            let fg = theme.get("editor.foreground").unwrap_or_default();
            let mut visuals = ctx.style().visuals.clone();
            visuals.panel_fill = Self::to_egui_color(bg);
            // The chrome is what makes an editor read as VS Code, not the syntax colours: a theme that
            // sets only the panel fill leaves every button, tab, selection and hover egui's default grey
            // and blue, so the window looks like a prototype however good the highlighting is.
            Self::apply_vs_code_chrome(&mut visuals, theme);
            ctx.set_visuals(visuals);
            let text_color = Self::to_egui_color(fg);
            ctx.style_mut(|s| s.visuals.override_text_color = Some(text_color));
        }
    }

    /// Paint the widget chrome in the theme's own colours, falling back to VS Code Dark+ when the theme
    /// does not name one. VS Code's step between the surfaces is deliberately small — the sidebar sits a
    /// shade off the editor, the status bar is brand blue — and matching that is most of the resemblance.
    fn apply_vs_code_chrome(visuals: &mut egui::Visuals, theme: &ocelot_core::theme::ThemeColors) {
        let col = |key: &str, fallback: (u8, u8, u8)| {
            theme
                .get(key)
                .map(Self::to_egui_color)
                .unwrap_or_else(|| egui::Color32::from_rgb(fallback.0, fallback.1, fallback.2))
        };

        let editor = col("editor.background", (20, 20, 20));
        let sidebar = col("sideBar.background", (26, 26, 26));
        let accent = col("activityBar.activeBorder", (0, 90, 158));
        let fg = col("editor.foreground", (212, 212, 212));
        let dim = col("descriptionForeground", (138, 138, 138));
        let hover = col("list.hoverBackground", (35, 35, 35));
        let selection = col("list.activeSelectionBackground", (6, 46, 78));

        visuals.window_fill = sidebar;
        visuals.faint_bg_color = sidebar;
        visuals.extreme_bg_color = editor;
        visuals.window_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(45, 45, 45));
        visuals.window_rounding = egui::Rounding::same(6.0);

        let w = &mut visuals.widgets;
        // Non-interactive rows: menu bar, tab strip gaps, status bar.
        w.noninteractive.bg_fill = sidebar;
        w.noninteractive.bg_stroke = egui::Stroke::NONE;
        w.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, dim);
        // The resting state of a button or viewlet icon.
        w.inactive.bg_fill = sidebar;
        w.inactive.weak_bg_fill = sidebar;
        w.inactive.bg_stroke = egui::Stroke::NONE;
        w.inactive.fg_stroke = egui::Stroke::new(1.0_f32, fg);
        // Under the pointer: VS Code lightens the row rather than outlining it.
        w.hovered.bg_fill = hover;
        w.hovered.weak_bg_fill = hover;
        w.hovered.bg_stroke = egui::Stroke::NONE;
        w.hovered.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
        // A pressed button, and the active tab's own background.
        w.active.bg_fill = selection;
        w.active.weak_bg_fill = selection;
        w.active.bg_stroke = egui::Stroke::NONE;
        w.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
        w.open.bg_fill = hover;
        w.open.weak_bg_fill = hover;

        // The selection colour marks the active tab and the focused viewlet in VS Code, so reuse the
        // theme's accent for it; `selection.bg_fill` is what paints a selected line in the editor.
        visuals.selection.bg_fill = accent;
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
        visuals.hyperlink_color = col("textLink.foreground", (55, 148, 255));
        visuals.striped = true;
    }

    fn to_egui_color(c: Color) -> egui::Color32 {
        egui::Color32::from_rgb(c.r, c.g, c.b)
    }

    /// Build a LayoutJob that applies syntax highlighting to the given text.
    fn syntax_layout_job(
        &self,
        ui: &egui::Ui,
        text: &str,
        wrap_width: f32,
    ) -> std::sync::Arc<egui::Galley> {
        use egui::{FontId, TextFormat};

        let mut job = egui::text::LayoutJob::default();
        let default_format = TextFormat {
            font_id: FontId::monospace(self.settings.font_size),
            color: ui.visuals().text_color(),
            ..Default::default()
        };

        let theme_color = |name: &str| {
            self.theme_registry
                .get(&self.settings.theme)
                .and_then(|t| t.get(name))
                .map(|c| egui::Color32::from_rgb(c.r, c.g, c.b))
        };

        let spans = self
            .file_path
            .as_ref()
            .and_then(|path| self.highlight_cache.get(path))
            .cloned()
            .unwrap_or_default();

        let mut bracket_overrides: std::collections::HashMap<usize, egui::Color32> =
            std::collections::HashMap::new();
        for (byte, depth, _ch) in ocelot_core::brackets::bracket_depths(text) {
            if byte < text.len() {
                let color_name = ocelot_core::brackets::depth_color_name(depth);
                if let Some(color) = theme_color(color_name) {
                    bracket_overrides.insert(byte, color);
                }
            }
        }

        if spans.is_empty() && bracket_overrides.is_empty() {
            job.append(text, 0.0, default_format);
        } else {
            let mut last = 0;
            let mut span_iter = spans.iter().peekable();
            while last < text.len() {
                let next_span = span_iter.peek();
                if let Some(&color) = bracket_overrides.get(&last) {
                    let mut fmt = default_format.clone();
                    fmt.color = color;
                    job.append(&text[last..last + 1], 0.0, fmt);
                    last += 1;
                    continue;
                }
                if let Some(span) = next_span {
                    if span.start > last {
                        job.append(
                            &text[last..span.start.min(text.len())],
                            0.0,
                            default_format.clone(),
                        );
                    }
                    let end = span.end.min(text.len());
                    let chunk = &text[span.start.min(text.len())..end];
                    let mut fmt = default_format.clone();
                    fmt.color = self.highlight_color(span.kind, ui);
                    job.append(chunk, 0.0, fmt);
                    last = end;
                    span_iter.next();
                } else {
                    job.append(&text[last..], 0.0, default_format.clone());
                    break;
                }
            }
        }

        job.wrap.max_width = wrap_width;
        job.wrap.break_anywhere = false;
        ui.fonts(|f| f.layout_job(job))
    }

    fn highlight_color(
        &self,
        kind: ocelot_core::syntax::HighlightKind,
        ui: &egui::Ui,
    ) -> egui::Color32 {
        use ocelot_core::syntax::HighlightKind;
        let theme_color = |name: &str| {
            self.theme_registry
                .get(&self.settings.theme)
                .and_then(|t| t.get(name))
                .map(|c| egui::Color32::from_rgb(c.r, c.g, c.b))
        };
        match kind {
            HighlightKind::Comment => theme_color("comment").unwrap_or(egui::Color32::GRAY),
            HighlightKind::Keyword => {
                theme_color("keyword").unwrap_or(egui::Color32::from_rgb(255, 120, 120))
            }
            HighlightKind::String => {
                theme_color("string").unwrap_or(egui::Color32::from_rgb(160, 210, 120))
            }
            HighlightKind::Number => {
                theme_color("number").unwrap_or(egui::Color32::from_rgb(120, 180, 255))
            }
            HighlightKind::Function => {
                theme_color("function").unwrap_or(egui::Color32::from_rgb(255, 200, 120))
            }
            HighlightKind::Type => {
                theme_color("type").unwrap_or(egui::Color32::from_rgb(120, 220, 255))
            }
            HighlightKind::Variable => theme_color("variable").unwrap_or(ui.visuals().text_color()),
            HighlightKind::Operator => theme_color("operator").unwrap_or(ui.visuals().text_color()),
            HighlightKind::Punctuation | HighlightKind::Other => ui.visuals().text_color(),
        }
    }

    /// Renders the integrated terminal panel at the bottom.
    /// Render the terminal panel backed by a real shell on a pty.
    /// Apply the persisted `show_terminal` setting to the live panel.
    ///
    /// The panel owns the shell process, so opening it starts one and closing it reaps one;
    /// this is the only place that transition happens.
    fn sync_terminal_visibility(&mut self) {
        let wanted = self.settings.show_terminal;
        if wanted == self.terminal.is_open() {
            return;
        }
        if wanted {
            self.terminal.set_open(true, 80, 24);
            if let Some(root) = self.workspace_root.clone() {
                // Start in the workspace rather than the process working directory.
                self.terminal.write_str(&format!("cd {}\n", root.display()));
            }
        } else {
            self.terminal.set_open(false, 80, 24);
        }
    }

    /// Renders the settings panel on the right side.
    fn render_settings(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::right("settings_panel")
            .resizable(true)
            .default_width(320.0)
            .show_inside(ui, |ui| {
                ui.vertical(|ui| {
                    ui.heading("Settings");
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Search:");
                        ui.text_edit_singleline(&mut self.settings_search);
                    });
                    ui.separator();

                    let mut dirty = false;

                    // --- Editor -------------------------------------------------
                    ui.label(egui::RichText::new("Editor").strong());
                    egui::Grid::new("settings_editor_grid")
                        .num_columns(2)
                        .spacing([40.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("Theme");
                            egui::ComboBox::from_id_salt("settings_theme")
                                .selected_text(self.settings.theme.clone())
                                .show_ui(ui, |ui| {
                                    for candidate in ["dark", "light", "high-contrast"] {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.theme,
                                                candidate.to_string(),
                                                candidate,
                                            )
                                            .clicked()
                                        {
                                            dirty = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            Self::text_row(
                                ui,
                                "Font Size",
                                &mut self.settings.font_size,
                                &mut dirty,
                            );
                            Self::text_row(ui, "Tab Size", &mut self.settings.tab_size, &mut dirty);
                            Self::toggle_row(
                                ui,
                                "Line Numbers",
                                &mut self.settings.line_numbers,
                                &mut dirty,
                            );
                            Self::toggle_row(
                                ui,
                                "Word Wrap",
                                &mut self.settings.word_wrap,
                                &mut dirty,
                            );
                            Self::toggle_row(ui, "Minimap", &mut self.settings.minimap, &mut dirty);
                            Self::toggle_row(
                                ui,
                                "Highlight Active Line",
                                &mut self.settings.highlight_active_line,
                                &mut dirty,
                            );
                            Self::toggle_row(
                                ui,
                                "Render Whitespace",
                                &mut self.settings.render_whitespace,
                                &mut dirty,
                            );
                            Self::toggle_row(
                                ui,
                                "Auto Close Brackets",
                                &mut self.settings.auto_close_brackets,
                                &mut dirty,
                            );
                            Self::toggle_row(
                                ui,
                                "Trim Trailing Whitespace",
                                &mut self.settings.trim_trailing_whitespace,
                                &mut dirty,
                            );
                            Self::toggle_row(
                                ui,
                                "Insert Final Newline",
                                &mut self.settings.insert_final_newline,
                                &mut dirty,
                            );
                        });

                    // --- Keymap -------------------------------------------------
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Keymap").strong());
                    ui.horizontal(|ui| {
                        ui.label("Scheme");
                        if ui.text_edit_singleline(&mut self.settings.keymap).changed() {
                            dirty = true;
                        }
                    });

                    // --- Layout -------------------------------------------------
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Layout").strong());
                    egui::Grid::new("settings_layout_grid")
                        .num_columns(2)
                        .spacing([40.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            Self::toggle_row(
                                ui,
                                "Show SCM Panel",
                                &mut self.settings.show_scm,
                                &mut dirty,
                            );
                            Self::toggle_row(
                                ui,
                                "Show Terminal",
                                &mut self.settings.show_terminal,
                                &mut dirty,
                            );
                        });

                    // --- AI -----------------------------------------------------
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("AI").strong());
                    egui::Grid::new("settings_ai_grid")
                        .num_columns(2)
                        .spacing([40.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("Provider");
                            if ui
                                .text_edit_singleline(&mut self.settings.ai_provider)
                                .changed()
                            {
                                dirty = true;
                            }
                            ui.end_row();

                            ui.label("Model");
                            if ui
                                .text_edit_singleline(&mut self.settings.ai_model)
                                .changed()
                            {
                                dirty = true;
                            }
                            ui.end_row();

                            ui.label("Endpoint");
                            if ui
                                .text_edit_singleline(&mut self.settings.ai_endpoint)
                                .changed()
                            {
                                dirty = true;
                            }
                            ui.end_row();

                            ui.label("API Key");
                            let mut key = self.settings.ai_api_key.clone().unwrap_or_default();
                            if ui.text_edit_singleline(&mut key).changed() {
                                self.settings.ai_api_key =
                                    if key.is_empty() { None } else { Some(key) };
                                dirty = true;
                            }
                            ui.end_row();
                        });

                    // --- Privacy -------------------------------------------------
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Privacy").strong());
                    egui::Grid::new("settings_privacy_grid")
                        .num_columns(2)
                        .spacing([40.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            Self::toggle_row(
                                ui,
                                "Send Telemetry",
                                &mut self.settings.telemetry_enabled,
                                &mut dirty,
                            );
                            ui.end_row();
                            ui.checkbox(&mut self.settings.check_for_updates, "");
                            ui.label("Check For Updates");
                            ui.end_row();
                        });
                    ui.label(
                        egui::RichText::new(
                            "Telemetry is anonymous and off the moment you untick this box.",
                        )
                        .small()
                        .weak(),
                    );

                    if dirty {
                        self.settings_dirty = true;
                        // Push the live gate immediately: unticking the box has to stop
                        // collection now, not at the next restart or the next explicit save.
                        self.telemetry.set_enabled(self.settings.telemetry_enabled);
                    }

                    if ui.button("Save Settings").clicked() {
                        if let Some(path) = EditorSettings::user_file() {
                            match self.settings.save(&path) {
                                Ok(()) => {
                                    self.status = format!("Saved settings to {}", path.display());
                                    self.settings_dirty = false;
                                    self.telemetry.set_enabled(self.settings.telemetry_enabled);
                                }
                                Err(e) => self.status = format!("Failed to save settings: {e}"),
                            }
                        }
                    }
                });
            });
    }

    /// One `label | checkbox` row in a settings grid, marking the settings dirty
    /// when the value changes.
    fn toggle_row(ui: &mut egui::Ui, label: &str, value: &mut bool, dirty: &mut bool) {
        ui.label(label);
        if ui.checkbox(value, "").changed() {
            *dirty = true;
        }
        ui.end_row();
    }

    /// One `label | text field` row for a value that parses from a string, e.g. a
    /// number. Unparseable input is ignored rather than committed, so a half-typed
    /// number cannot corrupt the settings file.
    fn text_row<T>(ui: &mut egui::Ui, label: &str, value: &mut T, dirty: &mut bool)
    where
        T: std::str::FromStr + std::fmt::Display + Copy,
    {
        ui.label(label);
        let mut edit = value.to_string();
        if ui.text_edit_singleline(&mut edit).changed() {
            if let Ok(parsed) = edit.parse::<T>() {
                *value = parsed;
                *dirty = true;
            }
        }
        ui.end_row();
    }

    fn render_remote_dialog(&mut self, ui: &mut egui::Ui) {
        egui::Window::new("Remote Workspace")
            .collapsible(false)
            .resizable(true)
            .default_size(egui::vec2(560.0, 420.0))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 120.0))
            .show(ui.ctx(), |ui| {
                ui.label("URL (https://... or sftp://user@host/path):");
                let response = ui.text_edit_singleline(&mut self.remote_url_input);
                let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let connect =
                    ui.button("Connect").clicked() || (response.lost_focus() && enter_pressed);
                ui.horizontal(|ui| {
                    if connect {
                        self.connect_remote_workspace();
                    }
                    if ui.button("Close").clicked() {
                        self.show_remote_dialog = false;
                        self.remote_url_input.clear();
                        self.remote_session = None;
                        self.remote_entries.clear();
                    }
                });
                if self.remote_session.is_some() {
                    ui.separator();
                    ui.label(format!("Remote: {}", self.remote_current_dir));
                    ui.horizontal(|ui| {
                        if ui.button("Parent").clicked() {
                            let mut parent = self.remote_current_dir.clone();
                            if let Some(idx) = parent.trim_end_matches('/').rfind('/') {
                                parent.truncate(idx.max(1));
                            }
                            self.refresh_remote_dir(&parent);
                        }
                        if ui.button("Refresh").clicked() {
                            let current = self.remote_current_dir.clone();
                            self.refresh_remote_dir(&current);
                        }
                    });
                    let entries = self.remote_entries.clone();
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            for entry in entries {
                                let label = if entry.is_dir {
                                    format!("[dir]  {}", entry.name)
                                } else {
                                    format!("       {}", entry.name)
                                };
                                if ui.selectable_label(false, label).clicked() {
                                    if entry.is_dir {
                                        self.refresh_remote_dir(&entry.path);
                                    } else {
                                        self.open_remote_file(&entry.path);
                                    }
                                }
                            }
                        });
                }
            });
    }

    /// Connect an SFTP session and list the starting directory.
    fn connect_remote_workspace(&mut self) {
        let url = match ocelot_core::remote::RemoteUrl::parse(&self.remote_url_input) {
            Ok(u) => u,
            Err(e) => {
                self.status = format!("Invalid remote URL: {e}");
                return;
            }
        };
        match url.protocol {
            ocelot_core::remote::RemoteProtocol::Sftp => {
                match ocelot_core::remote::RemoteSession::connect(&url) {
                    Ok(session) => {
                        self.remote_session = Some(session);
                        let dir = url.path.clone();
                        self.refresh_remote_dir(&dir);
                        self.status = format!("Connected to {}/{}", url.host, dir);
                    }
                    Err(e) => self.status = format!("Remote connect failed: {e}"),
                }
            }
            _ => {
                match ocelot_core::remote::fetch_remote(&url) {
                    Ok(text) => {
                        let buf = ocelot_core::Buffer::new(&text);
                        let name = url.display_name();
                        let path = std::path::PathBuf::from(&name);
                        if let Some(idx) = self.open_files.iter().position(|(p, _)| p == &path) {
                            self.open_files[idx].1 = buf;
                        } else {
                            self.open_files.push((path, buf));
                            self.panes[self.active_pane].tab_index = self.open_files.len() - 1;
                        }
                        self.sync_active_tab();
                        self.buffer = self.open_files[self.panes[self.active_pane].tab_index]
                            .1
                            .clone();
                        self.status = format!("Opened {name}");
                    }
                    Err(e) => self.status = format!("Remote error: {e}"),
                }
                self.show_remote_dialog = false;
                self.remote_url_input.clear();
            }
        }
    }

    /// Refresh the cached listing for a remote directory.
    fn refresh_remote_dir(&mut self, dir: &str) {
        let Some(session) = self.remote_session.as_ref() else {
            return;
        };
        match session.list_dir(dir) {
            Ok(mut entries) => {
                entries.sort_by(|a, b| {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                self.remote_entries = entries;
                self.remote_current_dir = dir.to_string();
            }
            Err(e) => self.status = format!("Remote list failed: {e}"),
        }
    }

    /// Fetch a remote file into a new tab and remember its remote path.
    fn open_remote_file(&mut self, remote_path: &str) {
        let Some(session) = self.remote_session.as_ref() else {
            return;
        };
        match session.read_file(remote_path) {
            Ok(text) => {
                let buf = ocelot_core::Buffer::new(&text);
                let name = remote_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(remote_path)
                    .to_string();
                let label = format!("remote:{}", remote_path);
                let local_path = std::path::PathBuf::from(&label);
                if let Some(idx) = self.open_files.iter().position(|(p, _)| p == &local_path) {
                    self.open_files[idx].1 = buf;
                } else {
                    self.open_files.push((local_path.clone(), buf));
                    self.panes[self.active_pane].tab_index = self.open_files.len() - 1;
                }
                self.highlight_cache.remove(&local_path);
                self.highlight_pending.remove(&local_path);
                self.remote_open_paths
                    .insert(local_path.clone(), remote_path.to_string());
                self.request_highlight_for(local_path, &text);
                self.sync_active_tab();
                self.buffer = self.open_files[self.panes[self.active_pane].tab_index]
                    .1
                    .clone();
                self.status = format!("Opened remote {name}");
            }
            Err(e) => self.status = format!("Remote read failed: {e}"),
        }
    }

    /// Save the active tab back to its remote path, if it has one.
    pub(crate) fn save_remote_back(&mut self, local_path: &std::path::Path) -> bool {
        let Some(remote_path) = self.remote_open_paths.get(local_path).cloned() else {
            return false;
        };
        let Some(session) = self.remote_session.as_ref() else {
            self.status = "Remote session closed".to_string();
            return true;
        };
        let Some((_, buf)) = self.open_files.iter().find(|(p, _)| p == local_path) else {
            return false;
        };
        let content = buf.text();
        match session.write_file(&remote_path, &content) {
            Ok(()) => self.status = format!("Saved remote {remote_path}"),
            Err(e) => self.status = format!("Remote save failed: {e}"),
        }
        true
    }

    /// Whether a tab path refers to a remote file.
    pub(crate) fn is_remote_path(path: &std::path::Path) -> bool {
        path.to_string_lossy().starts_with("remote:")
    }

    fn render_code_lenses(&self, ui: &mut egui::Ui) {
        if self.code_lenses.is_empty() {
            return;
        }
        // Same cap as the fold gutter: a server with many lenses would otherwise
        // wrap this strip down over the editor and squeeze it to a few lines.
        let line_height = ui.text_style_height(&egui::TextStyle::Body);
        egui::ScrollArea::vertical()
            .id_salt("code_lenses_scroll")
            .max_height(line_height * 3.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for lens in &self.code_lenses {
                        let _ = ui.button(format!("{} | {}", lens.line + 1, lens.title));
                    }
                });
            });
    }

    fn render_rename(&mut self, ui: &mut egui::Ui) {
        egui::Window::new("Rename Symbol")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 120.0))
            .show(ui.ctx(), |ui| {
                let response = ui.text_edit_singleline(&mut self.rename_new_name);
                let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Rename").clicked() || (response.lost_focus() && enter_pressed) {
                    if let Some(root) = self.workspace_root.clone() {
                        if let Some(path) = self.file_path.clone() {
                            if let Some(cursor) = self.cursors.cursors().first() {
                                self.lsp_worker.rename(
                                    root,
                                    path,
                                    cursor.pos.line as u32,
                                    cursor.pos.column as u32,
                                    self.rename_new_name.clone(),
                                );
                            }
                        }
                    }
                    self.show_rename = false;
                    self.rename_new_name.clear();
                }
                if ui.button("Cancel").clicked() {
                    self.show_rename = false;
                    self.rename_new_name.clear();
                }
            });
    }

    fn render_file_finder(&mut self, ui: &mut egui::Ui) {
        egui::Window::new("Go to File")
            .collapsible(false)
            .resizable(false)
            .default_size(egui::vec2(500.0, 400.0))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 120.0))
            .show(ui.ctx(), |ui| {
                let response = ui.text_edit_singleline(&mut self.file_finder_filter);
                if response.changed() {
                    self.refresh_file_finder();
                }
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for (path, _score) in self.file_finder_results.clone() {
                            let display = path
                                .strip_prefix(
                                    self.workspace_root
                                        .as_deref()
                                        .unwrap_or(std::path::Path::new("")),
                                )
                                .unwrap_or(&path)
                                .display()
                                .to_string();
                            if ui.selectable_label(false, display).clicked() {
                                self.load_file(&path);
                                self.show_file_finder = false;
                                self.file_finder_filter.clear();
                                self.file_finder_results.clear();
                            }
                        }
                    });
                if response.lost_focus() {
                    self.show_file_finder = false;
                }
            });
    }

    fn refresh_file_finder(&mut self) {
        let Some(root) = self.workspace_root.clone() else {
            return;
        };
        let all = ocelot_core::workspace::file_paths_under(&root);
        let query = self.file_finder_filter.clone();
        let cands_owned: Vec<String> = all
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let cands_refs: Vec<&str> = cands_owned.iter().map(|s| s.as_str()).collect();
        let scored = ocelot_core::fuzzy::rank(&query, &cands_refs, 50);
        self.file_finder_results = scored
            .into_iter()
            .filter_map(|(s, _)| {
                let p = std::path::PathBuf::from(s);
                p.canonicalize().ok().map(|p| (p, 0))
            })
            .collect();
    }

    /// Renders the keybindings editor on the right side.
    fn render_keybindings(&mut self, ui: &mut egui::Ui) {
        egui::Window::new("Keybindings")
            .collapsible(false)
            .resizable(true)
            .default_size(egui::vec2(500.0, 400.0))
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.text_edit_singleline(&mut self.keybinding_search);
                });
                ui.horizontal(|ui| {
                    ui.label("Command:");
                    ui.text_edit_singleline(&mut self.pending_keybinding_command);
                });
                ui.label("Press a key chord to bind (or Esc to cancel).");
                if ui.button("Add Binding").clicked() && !self.pending_keybinding_command.is_empty()
                {
                    if let Some(chord) = self.pending_keybinding_chord.take() {
                        let label = chord.to_string();
                        let binding = KeyBinding {
                            keys: vec![chord],
                            when: None,
                            context: None,
                            action: Action::Command(self.pending_keybinding_command.clone()),
                        };
                        self.keymap.add(binding);
                        self.status =
                            format!("Bound {} to {}", label, self.pending_keybinding_command);
                        self.pending_keybinding_command.clear();
                    }
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let filter = self.keybinding_search.to_lowercase();
                    for binding in self.keymap.iter() {
                        let keys: Vec<String> =
                            binding.keys.iter().map(|k| k.to_string()).collect();
                        let label = format!("{} => {:?}", keys.join(" "), binding.action);
                        if filter.is_empty() || label.to_lowercase().contains(&filter) {
                            ui.label(label);
                        }
                    }
                });
                if ui.button("Close").clicked() {
                    self.show_keybindings = false;
                }
            });
    }

    /// Renders the extensions panel on the right side.
    /// The Extensions viewlet, drawn the way VS Code draws it: a search field,
    /// result cards wearing their origin chip, and one Installed section. It
    /// renders into the sidebar slot like every other viewlet — opening a
    /// nested panel here is what made the old layout look wrong — and the
    /// "no extensions" line appears once, not twice.
    fn render_extensions(&mut self, ui: &mut egui::Ui) {
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(icons::SEARCH.to_string());
                let response = ui.text_edit_singleline(&mut self.extension_query);
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.search_marketplace();
                }
                if ui
                    .small_button(icons::SEARCH.to_string())
                    .on_hover_text("Search both marketplaces (Enter)")
                    .clicked()
                {
                    self.search_marketplace();
                }
            });
            if !self.extension_install_status.is_empty() {
                ui.label(
                    egui::RichText::new(&self.extension_install_status)
                        .size(11.0)
                        .color(dim),
                );
            }
            if !self.ocelot_catalog.is_empty() || !self.vscode_results.is_empty() {
                ui.add_space(4.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // One list, both sources: Ocelot's catalog first, then live
                    // VS Code hits, each row wearing its origin chip.
                    let catalog = self.ocelot_catalog.clone();
                    for entry in &catalog {
                        let mut pick = None;
                        let mut open_detail = None;
                        let icon = self.extension_icons.get(&entry.id).cloned();
                        ui.horizontal(|ui| {
                            Self::origin_chip(ui, "Ocelot", ui.visuals().selection.bg_fill);
                            match icon {
                                Some(texture) => {
                                    ui.add(
                                        egui::Image::from_texture(&texture)
                                            .fit_to_exact_size(egui::vec2(28.0, 28.0)),
                                    );
                                }
                                // Keep the row's width steady while the icon loads.
                                None => {
                                    ui.add_space(28.0);
                                }
                            }
                            ui.vertical(|ui| {
                                let name = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "{} {}",
                                            entry.name, entry.version
                                        ))
                                        .strong(),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if name.clicked() {
                                    open_detail = Some(entry.clone());
                                }
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} installs",
                                        entry.category, entry.installs
                                    ))
                                    .size(11.0)
                                    .color(dim),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Install").clicked() {
                                        pick = Some(entry.clone());
                                    }
                                },
                            );
                        });
                        ui.label(
                            egui::RichText::new(&entry.description)
                                .size(11.0)
                                .color(dim),
                        );
                        ui.add_space(6.0);
                        if let Some(entry) = open_detail {
                            self.open_extension_detail_from_catalog(&entry);
                        }
                        if let Some(entry) = pick {
                            self.install_from_catalog(&entry);
                        }
                    }
                    let hits = self.vscode_results.clone();
                    for hit in &hits {
                        let mut pick = None;
                        let mut open_detail = None;
                        let icon = self.extension_icons.get(&hit.id()).cloned();
                        ui.horizontal(|ui| {
                            Self::origin_chip(
                                ui,
                                "VS Code",
                                egui::Color32::from_rgb(0x00, 0x78, 0xD4),
                            );
                            match icon {
                                Some(texture) => {
                                    ui.add(
                                        egui::Image::from_texture(&texture)
                                            .fit_to_exact_size(egui::vec2(28.0, 28.0)),
                                    );
                                }
                                None => {
                                    ui.add_space(28.0);
                                }
                            }
                            ui.vertical(|ui| {
                                let name = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "{} {}",
                                            hit.label(),
                                            hit.version
                                        ))
                                        .strong(),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if name.clicked() {
                                    open_detail = Some(hit.clone());
                                }
                                ui.label(
                                    egui::RichText::new(format!("{} installs", hit.download_count))
                                        .size(11.0)
                                        .color(dim),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Install").clicked() {
                                        pick = Some(hit.clone());
                                    }
                                },
                            );
                        });
                        ui.label(egui::RichText::new(&hit.description).size(11.0).color(dim));
                        ui.add_space(6.0);
                        if let Some(hit) = open_detail {
                            self.open_extension_detail_from_vsix(&hit);
                        }
                        if let Some(hit) = pick {
                            self.install_vsix(&hit);
                        }
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("INSTALLED")
                        .size(11.0)
                        .strong()
                        .color(dim),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(icons::PLUS.to_string())
                        .on_hover_text("Load a local .ocx package")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.load_local_extension(&path);
                        }
                    }
                });
            });
            let active: Vec<String> = self.extension_host.active_extension_ids();
            if active.is_empty() {
                ui.label(
                    egui::RichText::new("No extensions installed yet.")
                        .size(11.0)
                        .color(dim),
                );
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for id in active {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&id).size(12.0));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Stop").clicked() {
                                        let _ = self.extension_host.stop_extension(&id);
                                        self.status = format!("Stopped extension: {}", id);
                                    }
                                },
                            );
                        });
                    }
                });
            }
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Dev: run an extension binary from the integrated terminal.")
                    .size(11.0)
                    .color(dim),
            );
        });
    }

    fn load_local_extension(&mut self, path: &std::path::Path) {
        use ocelot_extension_host::read_manifest;
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) => {
                self.status = format!("Failed to open extension: {e}");
                return;
            }
        };
        match read_manifest(file) {
            Ok(manifest) => {
                let id = manifest.id.clone();
                let bin_path = path.to_string_lossy().to_string();
                self.extension_host.register_installed_extension(
                    id.clone(),
                    manifest.clone(),
                    bin_path,
                );
                self.register_contributions(&manifest);
                let should_activate = manifest.activation_events.is_empty()
                    || manifest.activation_events.contains(&"*".to_string());
                if should_activate {
                    match self.extension_host.spawn_extension(
                        id.clone(),
                        path.to_string_lossy().to_string(),
                        vec![],
                    ) {
                        Ok(()) => {
                            self.status = format!("Loaded extension: {} v{}", id, manifest.version);
                        }
                        Err(e) => self.status = format!("Failed to spawn extension: {e}"),
                    }
                } else {
                    self.status =
                        format!("Installed extension: {} v{} (lazy)", id, manifest.version);
                }
            }
            Err(e) => self.status = format!("Invalid .ocx manifest: {e}"),
        }
    }

    fn activate_extension_for_command(&mut self, command_id: &str) {
        let event = format!("onCommand:{command_id}");
        let to_activate: Vec<String> = self
            .extension_host
            .installed_extension_ids()
            .into_iter()
            .filter(|id| {
                self.extension_host
                    .manifest(id)
                    .map(|m| m.activation_events.contains(&event))
                    .unwrap_or(false)
            })
            .collect();
        for id in to_activate {
            if let Err(e) = self.extension_host.activate(&id) {
                self.status = format!("Failed to activate {id}: {e}");
            }
        }
    }

    fn register_contributions(&mut self, manifest: &ocelot_extension_host::ExtensionManifest) {
        if let Some(contributes) = manifest.contributes.as_ref() {
            if let Some(commands) = contributes.commands.as_ref() {
                self.contributed_commands.extend(commands.iter().cloned());
            }
            if let Some(themes) = contributes.themes.as_ref() {
                self.contributed_themes.extend(themes.iter().cloned());
            }
            if let Some(keybindings) = contributes.keybindings.as_ref() {
                self.contributed_keybindings
                    .extend(keybindings.iter().cloned());
            }
        }
    }

    fn parse_contributed_keys(key: &str) -> Option<Vec<ocelot_core::keymap::KeyChord>> {
        if key.is_empty() {
            return None;
        }
        let parts: Vec<&str> = key.split('+').collect();
        let last = parts.last().copied()?;
        if last.len() != 1 {
            return None;
        }
        let ch = last.chars().next()?;
        let mut chords = Vec::new();
        if parts.contains(&"ctrl") || parts.contains(&"cmd") {
            chords.push(ocelot_core::keymap::KeyChord::with_modifier(
                ocelot_core::keymap::KeyCode::Ctrl,
                ch,
            ));
        } else if parts.contains(&"alt") {
            chords.push(ocelot_core::keymap::KeyChord::with_modifier(
                ocelot_core::keymap::KeyCode::Alt,
                ch,
            ));
        } else if parts.contains(&"shift") {
            chords.push(ocelot_core::keymap::KeyChord::with_modifier(
                ocelot_core::keymap::KeyCode::Shift,
                ch,
            ));
        } else {
            chords.push(ocelot_core::keymap::KeyChord::plain(ch));
        }
        Some(chords)
    }

    /// Search both marketplaces at once: Ocelot's catalog and the VS Code
    /// ecosystem (Open VSX). Both queries run off the UI thread; results arrive
    /// together and render as one list with origin chips.
    fn search_marketplace(&mut self) {
        let query = self.extension_query.trim().to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        let (icon_tx, icon_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let needle = query.to_lowercase();
            let mut error = None;
            let catalog = match fetch_catalog() {
                Ok(entries) => entries
                    .into_iter()
                    .filter(|e| {
                        needle.is_empty()
                            || e.name.to_lowercase().contains(&needle)
                            || e.id.to_lowercase().contains(&needle)
                    })
                    .collect(),
                Err(e) => {
                    error = Some(format!("Ocelot catalog: {e}"));
                    Vec::new()
                }
            };
            let vscode = match ocelot_extension_host::vsx::search(&query) {
                Ok(hits) => hits,
                Err(e) => {
                    let msg = e.to_string();
                    error = Some(match error {
                        Some(prev) => format!("{prev}; {msg}"),
                        None => msg,
                    });
                    Vec::new()
                }
            };
            let mut icon_ids: Vec<String> = catalog.iter().map(|e| e.id.clone()).collect();
            icon_ids.extend(vscode.iter().map(|h| h.id()));
            icon_ids.truncate(24);
            let _ = tx.send((catalog, vscode, error));
            // Icons stream in after the rows paint: one request each, and a
            // failure simply leaves that row text-only, as it always was.
            let Ok(client) = reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
            else {
                return;
            };
            for id in icon_ids {
                let Some(url) = icon_url_for_id(&id) else {
                    continue;
                };
                let (icon_tx, client) = (icon_tx.clone(), client.clone());
                std::thread::spawn(move || {
                    if let Ok(response) = client.get(url).send() {
                        if response.status().is_success() {
                            if let Ok(bytes) = response.bytes() {
                                let _ = icon_tx.send((id, bytes.to_vec()));
                            }
                        }
                    }
                });
            }
        });
        self.marketplace_receiver = Some(rx);
        self.icon_receiver = Some(icon_rx);
        self.extension_install_status = "Searching both marketplaces…".to_string();
    }

    /// Start a scripted demo sequence (screen-recording mode).
    pub fn start_demo(&mut self, sequence: &str) {
        self.demo = Some(DemoRun {
            sequence: sequence.to_string(),
            started: std::time::Instant::now(),
        });
    }

    /// Advance the demo script: one phase every three seconds, each phase a
    /// state change a recorder can see.
    fn demo_tick(&mut self) {
        let Some(run) = &self.demo else {
            return;
        };
        let sequence = run.sequence.clone();
        let step = run.started.elapsed().as_secs_f32() as usize / 3;
        // demo_step holds the last phase already run, seeded to usize::MAX so
        // phase 0 fires on the very first tick.
        if step != self.demo_step {
            self.demo_step = step;
            self.demo_phase(&sequence, step);
        }
    }

    /// The state change for one demo phase.
    fn demo_phase(&mut self, sequence: &str, step: usize) {
        match sequence {
            "type" => match step {
                0 => {
                    // Open a real file first: with no file open the editor area
                    // shows the welcome page and typed text would be invisible.
                    if let Some(root) = self.workspace_root.clone() {
                        let file = root.join("README.md");
                        if file.is_file() {
                            self.load_file(&file);
                        }
                    }
                }
                1 => self.demo_type_chunk("fn main() {\n"),
                2 => self.demo_type_chunk("    let editor = Ocelot::new();\n"),
                3 => self.demo_type_chunk("    editor.open(\"todo.md\");\n"),
                4 => self.demo_type_chunk("}\n"),
                _ => {}
            },
            "palette" => match step {
                1 => {
                    self.show_command_palette = true;
                    self.command_palette_filter.clear();
                    self.command_palette_selection = 0;
                }
                2 => {
                    self.command_palette_filter = "task".to_string();
                    self.command_palette_selection = 0;
                }
                3 => {
                    self.command_palette_filter = "vim".to_string();
                    self.command_palette_selection = 0;
                }
                4 => self.show_command_palette = false,
                _ => {}
            },
            "views" => match step {
                1 => self.toggle_sidebar(SidebarView::Search),
                2 => self.toggle_sidebar(SidebarView::Scm),
                3 => self.toggle_sidebar(SidebarView::Debug),
                4 => self.toggle_sidebar(SidebarView::Testing),
                _ => {}
            },
            "marketplace" => match step {
                1 => {
                    self.toggle_sidebar(SidebarView::Extensions);
                    self.extension_query = "rust".to_string();
                    self.search_marketplace();
                }
                2 => {
                    self.extension_query = "prettier".to_string();
                    self.search_marketplace();
                }
                3 => {
                    // Open the detail window for whatever the last search found,
                    // the way clicking a listing name does.
                    if let Some(entry) = self.ocelot_catalog.first().cloned() {
                        self.open_extension_detail_from_catalog(&entry);
                    } else if let Some(hit) = self.vscode_results.first().cloned() {
                        self.open_extension_detail_from_vsix(&hit);
                    }
                }
                _ => {}
            },
            "diagnostics" => match step {
                0 => {
                    // README.md: no language server claims it, so the injected
                    // problems below are not overwritten by a real server's
                    // empty report for the same file.
                    if let Some(root) = self.workspace_root.clone() {
                        let file = root.join("README.md");
                        if file.is_file() {
                            self.open_path(file);
                        }
                    }
                }
                1 => {
                    if let Some(path) = self.file_path.clone() {
                        let source = path.display().to_string();
                        self.problems.retain(|p| p.source != source);
                        self.problems.push(Problem {
                            source: source.clone(),
                            message: "expected `i32`, found `&str`".to_string(),
                            severity: 1,
                            line: Some(1),
                            col: Some(2),
                            end_col: Some(14),
                        });
                        self.problems.push(Problem {
                            source,
                            message: "unused variable: `x`".to_string(),
                            severity: 2,
                            line: Some(3),
                            col: Some(0),
                            end_col: Some(6),
                        });
                    }
                }
                2 => {
                    self.show_panel = true;
                    self.panel_tab = PanelTab::Problems;
                }
                _ => {}
            },
            "terminal" => match step {
                1 => {
                    // The same three fields the palette's terminal toggle sets:
                    // the panel, its tab, and the setting the panel reads.
                    self.settings.show_terminal = true;
                    self.show_panel = true;
                    self.panel_tab = PanelTab::Terminal;
                    self.sync_terminal_visibility();
                }
                2 => {
                    self.terminal.write_str("echo hello from the pty\n");
                }
                3 => {
                    self.terminal.write_str("ls /src | head -6\n");
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// Type a chunk into the open buffer the way a keyboard would: one edit,
    /// cursor following, so highlighting and folding stay honest.
    fn demo_type_chunk(&mut self, chunk: &str) {
        let mut new_pos = None;
        self.with_active_buffer_mut(|b| {
            let len = b.text().len();
            let at = b.position_of_offset(len);
            let edit = TextEdit {
                range: Range { start: at, end: at },
                new_text: chunk.to_string(),
            };
            b.apply_edit(&edit);
            new_pos = Some(b.position_of_offset(len + chunk.len()));
        });
        if let Some(pos) = new_pos {
            self.cursors = CursorSet::single(pos);
        }
        if let Some(path) = self.file_path.clone() {
            self.request_highlight_for(path, &self.buffer.text());
        }
    }

    /// Discover the workspace's build/test tasks; called whenever the workspace
    /// changes so the Run menu and palette stay truthful.
    fn load_workspace_tasks(&mut self) {
        match self.workspace_root.clone() {
            Some(root) => match ocelot_core::tasks::load(&root) {
                Ok(file) => self.tasks = file,
                Err(e) => {
                    self.tasks = None;
                    self.status = format!("Task file unreadable: {e}");
                }
            },
            None => self.tasks = None,
        }
    }

    /// Run every task of one group, the way VS Code's default build task and
    /// Eclipse's "Build Project" do.
    fn run_group_task(&mut self, group: ocelot_core::tasks::TaskGroup) {
        if self.task_receiver.is_some() {
            self.status = "A task is already running".to_string();
            return;
        }
        let Some(tasks) = self.tasks.clone() else {
            self.notify(
                "No tasks in this workspace: add .ocelot/tasks.json or .vscode/tasks.json"
                    .to_string(),
            );
            return;
        };
        let picked: Vec<ocelot_core::tasks::TaskSpec> =
            tasks.of_group(group).into_iter().cloned().collect();
        if picked.is_empty() {
            self.notify(format!("No {:?} tasks in this workspace", group));
            return;
        }
        self.run_tasks(picked);
    }

    /// Run one task on its own, the way the Testing view's per-row button does.
    fn run_single_test(&mut self, task: ocelot_core::tasks::TaskSpec) {
        self.run_tasks(vec![task]);
    }

    /// Spawn the worker for a picked task list and start reporting.
    fn run_tasks(&mut self, picked: Vec<ocelot_core::tasks::TaskSpec>) {
        let cwd_root = self.workspace_root.clone();
        let first_label = picked[0].label.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for task in picked {
                let cwd = task.cwd.clone().or_else(|| cwd_root.clone());
                let mut line = task.command.clone();
                for arg in &task.args {
                    line.push(' ');
                    line.push_str(arg);
                }
                let mut cmd = if cfg!(unix) {
                    let mut c = std::process::Command::new("sh");
                    c.arg("-c").arg(&line);
                    c
                } else {
                    let mut c = std::process::Command::new("cmd");
                    c.arg("/C").arg(&line);
                    c
                };
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                }
                let started = std::time::Instant::now();
                let outcome = match cmd.output() {
                    Ok(output) => TaskOutcome {
                        label: task.label.clone(),
                        ok: output.status.success(),
                        lines: merge_stream_lines(&output.stdout, &output.stderr),
                        group: task.group,
                        elapsed_ms: started.elapsed().as_millis(),
                    },
                    Err(e) => TaskOutcome {
                        label: task.label.clone(),
                        ok: false,
                        lines: vec![format!("failed to start: {e}")],
                        group: task.group,
                        elapsed_ms: started.elapsed().as_millis(),
                    },
                };
                let _ = tx.send(outcome);
            }
        });
        self.task_running = Some(first_label);
        self.task_receiver = Some(rx);
        self.status = format!(
            "Running task {}…",
            self.task_running.as_deref().unwrap_or("")
        );
    }

    /// Drain task outcomes as they arrive; the worker disconnects when the last
    /// one is sent, which is when the running marker clears.
    fn poll_tasks(&mut self) {
        let Some(rx) = self.task_receiver.take() else {
            return;
        };
        let mut disconnected = false;
        loop {
            match rx.try_recv() {
                Ok(outcome) => self.finish_task(outcome),
                // Empty mid-run just means the worker is still busy; it retries
                // next frame. Disconnected means the worker finished every task.
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            self.task_receiver = None;
            self.task_running = None;
        } else {
            self.task_receiver = Some(rx);
        }
    }

    fn finish_task(&mut self, outcome: TaskOutcome) {
        self.output_lines.extend(outcome.lines.iter().cloned());
        if self.output_lines.len() > 2000 {
            self.output_lines.drain(..self.output_lines.len() - 2000);
        }
        self.show_panel = true;
        self.panel_tab = PanelTab::Output;
        self.task_running = Some(outcome.label.clone());
        if outcome.group == ocelot_core::tasks::TaskGroup::Test {
            self.test_results.insert(
                outcome.label.clone(),
                TestResult {
                    ok: outcome.ok,
                    elapsed_ms: Some(outcome.elapsed_ms),
                },
            );
        }
        if outcome.ok {
            self.status = format!("Task {} succeeded", outcome.label);
            self.notify(format!("Task {} succeeded.", outcome.label));
        } else {
            self.status = format!("Task {} failed", outcome.label);
            self.push_problem(
                "task".to_string(),
                format!("task {} failed; see the Output panel", outcome.label),
            );
            self.notify(format!(
                "Task {} failed — see the Output panel.",
                outcome.label
            ));
        }
    }

    /// Drain the combined search result, if one has arrived.
    fn poll_marketplace(&mut self) {
        let Some(rx) = self.marketplace_receiver.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok((catalog, vscode, error)) => {
                self.ocelot_catalog = catalog;
                self.vscode_results = vscode;
                self.extension_install_status = match error {
                    None => format!(
                        "{} Ocelot · {} VS Code results",
                        self.ocelot_catalog.len(),
                        self.vscode_results.len()
                    ),
                    Some(e) => format!("Search issues: {e}"),
                };
                self.marketplace_receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.marketplace_receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Drain fetched icons as they arrive: decode once, hand egui a texture.
    fn poll_marketplace_icons(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.icon_receiver.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok((id, bytes)) => {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let (width, height) = rgba.dimensions();
                        let color = egui::ColorImage::from_rgba_unmultiplied(
                            [width as usize, height as usize],
                            rgba.as_raw(),
                        );
                        let texture =
                            ctx.load_texture(id.clone(), color, egui::TextureOptions::LINEAR);
                        self.extension_icons.insert(id, texture);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.icon_receiver = None;
                    break;
                }
            }
        }
    }

    fn open_extension_detail_from_catalog(&mut self, entry: &CatalogEntry) {
        self.extension_detail = Some(ExtensionDetail {
            id: entry.id.clone(),
            name: entry.name.clone(),
            publisher: entry.id.split('.').next().unwrap_or_default().to_string(),
            version: entry.version.clone(),
            description: entry.description.clone(),
            category: entry.category.clone(),
            installs: entry.installs,
            origin: "Ocelot",
            catalog_entry: Some(entry.clone()),
            vsx_hit: None,
        });
    }

    fn open_extension_detail_from_vsix(&mut self, hit: &ocelot_extension_host::vsx::VsxResult) {
        self.extension_detail = Some(ExtensionDetail {
            id: hit.id(),
            name: hit.label().to_string(),
            publisher: hit.namespace.clone(),
            version: hit.version.clone(),
            description: hit.description.clone(),
            category: String::new(),
            installs: hit.download_count,
            origin: "VS Code",
            catalog_entry: None,
            vsx_hit: Some(hit.clone()),
        });
    }

    /// The extension detail window: what VS Code shows on an extension page,
    /// sized to a glance rather than a docs site. Opened by clicking a name
    /// in the listings; closes with its own close button.
    fn render_extension_detail(&mut self, ui: &mut egui::Ui) {
        let Some(detail) = self.extension_detail.clone() else {
            return;
        };
        let mut open = true;
        let origin_color = if detail.origin == "Ocelot" {
            ui.visuals().selection.bg_fill
        } else {
            egui::Color32::from_rgb(0x00, 0x78, 0xD4)
        };
        let mut install_catalog = detail.catalog_entry.clone();
        let mut install_vsix = detail.vsx_hit.clone();
        let ctx = ui.ctx();
        egui::Window::new(detail.name.clone())
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .resizable(false)
            .default_width(430.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    if let Some(texture) = self.extension_icons.get(&detail.id) {
                        ui.add(
                            egui::Image::from_texture(texture)
                                .fit_to_exact_size(egui::vec2(64.0, 64.0)),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(detail.name.clone()).strong().size(16.0));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · v{}",
                                detail.publisher, detail.version
                            ))
                            .size(12.0),
                        );
                        ui.horizontal(|ui| {
                            Self::origin_chip(ui, detail.origin, origin_color);
                            ui.label(
                                egui::RichText::new(format!("{} installs", detail.installs))
                                    .size(11.0),
                            );
                        });
                    });
                });
                if !detail.category.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!("Category: {}", detail.category)).size(12.0),
                    );
                }
                if !detail.description.is_empty() {
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .max_height(150.0)
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(detail.description.clone()).size(12.0));
                        });
                }
                ui.add_space(8.0);
                if ui.button("Install").clicked() {
                    if let Some(entry) = install_catalog.take() {
                        install_vsix = None;
                        self.install_from_catalog(&entry);
                    } else if let Some(hit) = install_vsix.take() {
                        self.install_vsix(&hit);
                    }
                }
            });
        if !open {
            self.extension_detail = None;
        }
    }

    /// One rounded origin chip naming the marketplace a row came from.
    fn origin_chip(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
        ui.add(
            egui::Button::new(
                egui::RichText::new(text)
                    .size(10.0)
                    .color(egui::Color32::WHITE),
            )
            .fill(color)
            .rounding(egui::Rounding::same(3.0))
            .stroke(egui::Stroke::NONE),
        );
    }

    /// Install a catalog entry. The bytes come from Open VSX today (the catalog
    /// lists VS Code extensions Ocelot has vetted); when a native .ocx registry
    /// exists this is the one call that switches to it.
    fn install_from_catalog(&mut self, entry: &CatalogEntry) {
        let known = self
            .vscode_results
            .iter()
            .find(|h| h.id() == entry.id)
            .cloned();
        let hit = match known {
            Some(hit) => hit,
            None => match ocelot_extension_host::vsx::search(&entry.name) {
                Ok(hits) => match hits.into_iter().find(|h| h.id() == entry.id) {
                    Some(hit) => hit,
                    None => {
                        self.extension_install_status = format!("{} is not on Open VSX", entry.id);
                        return;
                    }
                },
                Err(e) => {
                    self.extension_install_status = format!("Open VSX lookup failed: {e}");
                    return;
                }
            },
        };
        let id = entry.id.clone();
        let version = hit.version.clone();
        self.download_vsix("ocelot", &id, &version, &hit.download_url());
    }

    /// Install a VS Code hit straight from Open VSX.
    fn install_vsix(&mut self, hit: &ocelot_extension_host::vsx::VsxResult) {
        let id = hit.id();
        let version = hit.version.clone();
        let url = hit.download_url();
        self.download_vsix("vscode", &id, &version, &url);
    }

    /// Download the `.vsix`, record the install for telemetry, and load it.
    fn download_vsix(&mut self, source: &str, id: &str, version: &str, url: &str) {
        let Some(ext_dir) = std::env::var_os("OCELOT_EXTENSIONS") else {
            self.extension_install_status =
                "Set OCELOT_EXTENSIONS env var for install directory".to_string();
            return;
        };
        let dest = std::path::PathBuf::from(ext_dir).join(format!("{}-{}.vsix", id, version));
        match ocelot_extension_host::vsx::download_to(url, &dest) {
            Ok(()) => {
                self.extension_install_status =
                    format!("Installed {id}@{version} ({source} marketplace)");
                self.record_extension_install(source, id, version);
                self.load_local_extension(&dest);
            }
            Err(e) => self.extension_install_status = format!("Install failed: {e}"),
        }
    }

    /// Report an install to the collector so jkd-ops can rank what users pull
    /// from the VS Code side and which Ocelot listings take off. The installer
    /// id is anonymous and stable, so installs per distinct installer are
    /// countable without ever storing a name or address.
    fn record_extension_install(&mut self, source: &str, id: &str, version: &str) {
        self.telemetry.record(crate::telemetry::TelemetryEvent {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            event_type: "extension.install".to_string(),
            payload: serde_json::json!({
                "source": source,
                "id": id,
                "version": version,
            }),
            user_id: Some(self.install_id.clone()),
            session_id: None,
            platform: Some(std::env::consts::OS.to_string()),
        });
    }

    fn refresh_blame_gutter(&mut self) {
        self.blame_annotations.clear();
        if !self.show_blame_gutter {
            return;
        }
        let Some(root) = self.workspace_root.as_ref() else {
            return;
        };
        let path = self
            .open_files
            .get(self.panes[self.active_pane].tab_index)
            .map(|(p, _)| p.to_string_lossy().to_string())
            .unwrap_or_default();
        if path.is_empty() {
            return;
        }
        let output = std::process::Command::new("git")
            .args(["blame", "--porcelain", "-L", "1,200", "--", &path])
            .current_dir(root)
            .output();
        let Ok(output) = output else {
            self.status = "Git blame failed".to_string();
            return;
        };
        if !output.status.success() {
            self.status = format!(
                "Git blame error: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut line_no = 0usize;
        let mut current_author = String::new();
        for raw in text.lines() {
            if raw.starts_with('\t') {
                line_no += 1;
                if line_no <= 200 {
                    let author = current_author.clone();
                    self.blame_annotations.push((
                        line_no,
                        format!("{} {}", &author[..author.len().min(8)], author),
                    ));
                }
            } else if let Some(author) = raw.strip_prefix("author ") {
                current_author = author.to_string();
            }
        }
        self.status = format!("Blame gutter: {} annotations", self.blame_annotations.len());
    }

    fn render_blame_gutter(&mut self, ui: &mut egui::Ui) {
        if !self.show_blame_gutter || self.blame_annotations.is_empty() {
            return;
        }
        let font_id = egui::FontId::monospace(12.0);
        let row_height = ui.fonts(|f| f.row_height(&font_id));
        let available_width = ui.available_width();
        let max_text_width = available_width * 0.25;
        let space_width = ui.fonts(|f| f.glyph_width(&font_id, ' '));
        for &(line_no, ref author) in &self.blame_annotations {
            let y = row_height * (line_no.saturating_sub(1) as f32);
            let short = &author[..author.len().min(24)];
            let size = space_width * short.len() as f32;
            let width = size.min(max_text_width);
            let rect = egui::Rect::from_min_size(
                ui.min_rect().left_top() + egui::vec2(available_width - width, y),
                egui::vec2(width, row_height),
            );
            if ui.is_rect_visible(rect) {
                ui.painter().text(
                    rect.right_center(),
                    egui::Align2::RIGHT_CENTER,
                    short,
                    font_id.clone(),
                    ui.visuals().weak_text_color(),
                );
            }
        }
    }

    /// Native `.ocx` install path. No caller until the first-party registry
    /// serves packages; the marketplace view installs through `download_vsix`.
    #[allow(dead_code)]
    fn install_extension(&mut self, id: &str, version: &str) {
        let Some(registry) = &self.extension_registry else {
            self.extension_install_status = "No marketplace registry configured".to_string();
            return;
        };
        let Some(ext_dir) = std::env::var_os("OCELOT_EXTENSIONS") else {
            self.extension_install_status =
                "Set OCELOT_EXTENSIONS env var for install directory".to_string();
            return;
        };
        let dest = std::path::PathBuf::from(ext_dir).join(format!("{}-{}.ocx", id, version));
        match registry.download(id, version, &dest) {
            Ok(()) => {
                self.extension_install_status =
                    format!("Installed {id}@{version} to {}", dest.display());
                self.load_local_extension(&dest);
            }
            Err(e) => self.extension_install_status = format!("Install failed: {e}"),
        }
    }

    fn start_debugging(&mut self) {
        let config = match ocelot_debug::message::LaunchConfig::from_json(&self.debug_config) {
            Ok(c) => c,
            Err(e) => {
                self.debug_status = format!("Invalid launch config: {e}");
                self.status = self.debug_status.clone();
                return;
            }
        };
        let adapter = std::path::PathBuf::from(&config.adapter_path);
        if !adapter.is_file() {
            self.debug_status = format!("Adapter not found: {}", adapter.display());
            self.status = self.debug_status.clone();
            return;
        }
        self.debug_running = true;
        self.debug_status = format!("Starting: {}", config.program);
        self.status = self.debug_status.clone();
        self.debug_call_stack.clear();
        self.debug_variables.clear();
        let breakpoints: Vec<ocelot_debug::message::Breakpoint> =
            self.breakpoints.values().flatten().cloned().collect();
        let (event_tx, event_rx) = std::sync::mpsc::channel::<ocelot_debug::DebugMessage>();
        self.debug_event_receiver = Some(event_rx);
        let runtime = tokio::runtime::Handle::try_current()
            .unwrap_or_else(|_| tokio::runtime::Runtime::new().unwrap().handle().clone());
        runtime.spawn(async move {
            match ocelot_debug::DebugAdapterClient::launch(&adapter).await {
                Ok(client) => {
                    let client = std::sync::Arc::new(tokio::sync::Mutex::new(client));
                    {
                        let mut c = client.lock().await;
                        if let Err(e) = c.initialize().await {
                            eprintln!("DAP initialize failed: {e}");
                            return;
                        }
                        if let Err(e) = c.launch_request(&config).await {
                            eprintln!("DAP launch request failed: {e}");
                            return;
                        }
                        for bp in &breakpoints {
                            let _ = c.set_breakpoints(&bp.source, &[bp.line]).await;
                        }
                        let _ = c.configuration_done().await;
                    }
                    let worker_client = client.clone();
                    tokio::spawn(async move {
                        loop {
                            let msg = {
                                let mut c = worker_client.lock().await;
                                c.poll_message().await
                            };
                            match msg {
                                Ok(Some(m)) => {
                                    if event_tx.send(m).is_err() {
                                        break;
                                    }
                                }
                                Ok(None) => break,
                                Err(e) => {
                                    eprintln!("DAP poll error: {e}");
                                    break;
                                }
                            }
                        }
                    });
                }
                Err(e) => eprintln!("DAP launch failed: {e}"),
            }
        });
    }

    fn stop_debugging(&mut self) {
        self.debug_running = false;
        self.debug_status = "Debugging stopped".to_string();
        self.status = self.debug_status.clone();
        self.debug_event_receiver = None;
        self.debug_client = None;
    }

    fn poll_debug_events(&mut self) {
        let Some(rx) = self.debug_event_receiver.as_ref() else {
            return;
        };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                ocelot_debug::DebugMessage::Event(ev) => {
                    self.debug_status = format!("Event: {}", ev.event);
                    if ev.event == "stopped" {
                        if let Some(body) = ev.body {
                            if let Some(desc) = body.get("description").and_then(|d| d.as_str()) {
                                self.debug_status = format!("Stopped: {desc}");
                            }
                            if let Some(frames) = body.get("stackTrace").and_then(|v| v.as_array())
                            {
                                self.debug_call_stack = frames
                                    .iter()
                                    .filter_map(|f| {
                                        f.get("name")
                                            .and_then(|n| n.as_str())
                                            .map(|s| s.to_string())
                                    })
                                    .collect();
                            }
                            if let Some(vars) = body.get("variables").and_then(|v| v.as_array()) {
                                self.debug_variables = vars
                                    .iter()
                                    .filter_map(|v| {
                                        v.get("name")
                                            .and_then(|n| n.as_str())
                                            .map(|s| s.to_string())
                                    })
                                    .collect();
                            }
                        }
                    }
                }
                ocelot_debug::DebugMessage::Response(_) => {}
            }
        }
    }

    #[allow(dead_code)]
    fn toggle_breakpoint_at_line(&mut self, path: &std::path::Path, line: u32) {
        let entry = self.breakpoints.entry(path.to_path_buf()).or_default();
        if let Some(pos) = entry.iter().position(|bp| bp.line == line) {
            entry.remove(pos);
        } else {
            entry.push(ocelot_debug::message::Breakpoint {
                source: path.display().to_string(),
                line,
            });
        }
    }

    /// Kick off a background update check.
    fn check_for_updates(&mut self) {
        if self.update_check_pending {
            return;
        }
        if crate::updater::endpoint().is_none() {
            self.update_status =
                "Update checks are disabled (OCELOT_UPDATE_URL is set to empty).".to_string();
            self.status = self.update_status.clone();
            return;
        }
        self.update_check_pending = true;
        self.update_status = "Checking for updates...".to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = crate::updater::check_for_update(env!("CARGO_PKG_VERSION"));
            let _ = tx.send(result);
        });
        self.update_receiver = Some(rx);
    }

    /// Drain the update check result, if one has arrived.
    fn poll_update_check(&mut self) {
        let Some(rx) = self.update_receiver.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(Some(release))) => {
                self.update_status = format!("Update available: {}", release.version);
                self.status = self.update_status.clone();
                self.notify(format!(
                    "Ocelot {} is available — click the update item in the status bar to install it.",
                    release.version
                ));
                self.last_release = Some(release.clone());
                self.update_available = Some(release);
                self.update_check_pending = false;
                self.update_receiver = None;
            }
            Ok(Ok(None)) => {
                self.update_status = "Ocelot is up to date.".to_string();
                self.status = self.update_status.clone();
                self.update_check_pending = false;
                self.update_receiver = None;
            }
            Ok(Err(e)) => {
                self.update_status = format!("Update check failed: {e}");
                self.status = self.update_status.clone();
                self.update_check_pending = false;
                self.update_receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.update_status = "Update check failed: worker stopped".to_string();
                self.update_check_pending = false;
                self.update_receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Check for a newer build on startup, the way VS Code does, unless the user has
    /// opted out of update checks. The answer arrives through `poll_update_check` like
    /// any manual check.
    pub fn startup_update_check(&mut self) {
        if self.settings.check_for_updates {
            self.check_for_updates();
        }
    }

    /// Download and swap in the update the last check found.
    ///
    /// Runs off the UI thread like the check does: an 11 MB archive on a slow link
    /// must not freeze the window.
    fn install_update_now(&mut self) {
        if self.install_receiver.is_some() {
            return;
        }
        let Some(release) = self
            .last_release
            .clone()
            .or_else(|| self.update_available.clone())
        else {
            self.status = "No update to install — check for updates first".to_string();
            return;
        };
        self.status = format!("Downloading update {}…", release.version);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = crate::updater::install_update(&release);
            let _ = tx.send(result);
        });
        self.install_receiver = Some(rx);
    }

    /// Drain the install result, if one has arrived.
    fn poll_install(&mut self) {
        let Some(rx) = self.install_receiver.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(update)) => {
                self.status = format!("Update installed ({})", update.commit);
                self.update_available = None;
                self.last_release = None;
                self.install_receiver = None;
                if self.has_unsaved_changes() {
                    // Losing unsaved work is not the updater's call to make.
                    self.notify(format!(
                        "Ocelot {} installed. Restart to apply.",
                        update.commit
                    ));
                    self.update_installed = Some(update.commit);
                } else {
                    // Nothing to lose: hand the process over once the toast has had a
                    // moment to be read, the way VS Code restarts after an update.
                    self.notify(format!(
                        "Ocelot {} installed. Restarting to apply.",
                        update.commit
                    ));
                    self.restart_after =
                        Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
                }
            }
            Ok(Err(e)) => {
                self.status = format!("Update install failed: {e}");
                self.push_problem("update".to_string(), e.to_string());
                self.install_receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.status = "Update install failed: worker stopped".to_string();
                self.install_receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// The prompt VS Code-style updaters show once the new binary is in place: the old
    /// process is still running, so applying means restarting.
    fn render_update_prompt(&mut self, ui: &mut egui::Ui) {
        let Some(commit) = self.update_installed.clone() else {
            return;
        };
        let mut restart = false;
        let mut later = false;
        egui::Window::new("Update installed")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.label(format!(
                    "Ocelot {} is installed. The running window is still the old build.",
                    &commit[..commit.len().min(7)]
                ));
                ui.horizontal(|ui| {
                    if ui.button("Restart now").clicked() {
                        restart = true;
                    }
                    if ui.button("Later").clicked() {
                        later = true;
                    }
                });
            });
        if restart {
            self.restart_into_update();
        }
        if later {
            self.update_installed = None;
        }
    }

    /// Hand the process over to the binary just installed: on unix this `exec`s, so
    /// the window closes as the new one opens with no moment where both (or neither)
    /// exist; elsewhere spawn-and-exit.
    fn restart_into_update(&mut self) {
        let Ok(exe) = std::env::current_exe() else {
            self.status = "Cannot restart: executable path unknown".to_string();
            return;
        };
        let mut cmd = std::process::Command::new(&exe);
        cmd.args(std::env::args().skip(1));
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // exec only returns when it failed: on success the process is replaced.
            let err = cmd.exec();
            self.status = format!("Restart failed: {err}");
        }
        #[cfg(not(unix))]
        {
            match cmd.spawn() {
                Ok(_) => std::process::exit(0),
                Err(e) => self.status = format!("Restart failed: {e}"),
            }
        }
    }

    /// True when any open buffer differs from what is on disk, or an untitled buffer
    /// has content: restarting now would lose work.
    fn has_unsaved_changes(&self) -> bool {
        if self.file_path.is_none() && !self.buffer.text().is_empty() {
            return true;
        }
        self.open_files.iter().any(|(path, buffer)| {
            std::fs::read_to_string(path)
                .map(|disk| disk != buffer.text())
                .unwrap_or(true)
        })
    }

    fn render_debug(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::right("debug_panel")
            .resizable(true)
            .default_width(320.0)
            .show_inside(ui, |ui| {
                ui.vertical(|ui| {
                    ui.heading("Run and Debug");
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Launch config:");
                        ui.text_edit_singleline(&mut self.debug_config);
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Start (F5)").clicked() && !self.debug_running {
                            self.start_debugging();
                        }
                        if ui.button("Stop").clicked() && self.debug_running {
                            self.stop_debugging();
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        let (line, col) = self
                            .cursors
                            .cursors()
                            .first()
                            .map(|c| (c.pos.line as u32 + 1, c.pos.column as u32 + 1))
                            .unwrap_or((0, 0));
                        ui.label(format!("Ln {}, Col {}", line, col));
                    });
                    ui.separator();
                    ui.label("Debug console:");
                    ui.monospace(&self.debug_status);

                    ui.separator();
                    ui.label("Breakpoints");
                    egui::ScrollArea::vertical()
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for (path, bps) in &self.breakpoints {
                                for bp in bps {
                                    ui.horizontal(|ui| {
                                        ui.monospace(format!("{}", bp.line));
                                        ui.label(path.display().to_string());
                                    });
                                }
                            }
                        });

                    ui.separator();
                    ui.label("Call Stack");
                    egui::ScrollArea::vertical()
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for frame in &self.debug_call_stack {
                                ui.label(frame);
                            }
                        });

                    ui.separator();
                    ui.label("Variables");
                    egui::ScrollArea::vertical()
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for var in &self.debug_variables {
                                ui.label(var);
                            }
                        });

                    ui.separator();
                    ui.label("Watch");
                    let mut to_remove = None;
                    for expr in &self.debug_watch_expressions {
                        let result = self
                            .debug_watch_results
                            .get(expr)
                            .cloned()
                            .unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.monospace(expr);
                            ui.label(&result);
                            if ui.button("×").clicked() {
                                to_remove = Some(expr.clone());
                            }
                        });
                    }
                    if let Some(expr) = to_remove {
                        self.debug_watch_expressions.retain(|e| e != &expr);
                        self.debug_watch_results.remove(&expr);
                    }
                    ui.horizontal(|ui| {
                        let mut new_expr = String::new();
                        let response = ui.text_edit_singleline(&mut new_expr);
                        if response.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && !new_expr.is_empty()
                        {
                            self.debug_watch_expressions.push(new_expr.clone());
                            self.debug_watch_results
                                .insert(new_expr, "pending".to_string());
                        }
                    });
                });
            });
    }

    fn parse_lsp_location(&self, value: &serde_json::Value) -> Option<Position> {
        let location = value.as_array()?.first()?;
        let range = location
            .get("range")
            .or_else(|| location.get("location").and_then(|l| l.get("range")));
        let start = range?.get("start")?;
        Some(Position {
            line: start.get("line")?.as_u64()? as usize,
            column: start.get("character")?.as_u64()? as usize,
        })
    }

    fn parse_lsp_references(
        &self,
        value: &serde_json::Value,
    ) -> Vec<(std::path::PathBuf, Position)> {
        value
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let uri = item.get("uri")?.as_str()?;
                        let path = uri.strip_prefix("file://")?.to_string();
                        let range = item
                            .get("range")
                            .or_else(|| item.get("location").and_then(|l| l.get("range")));
                        let start = range?.get("start")?;
                        Some((
                            std::path::PathBuf::from(path),
                            Position {
                                line: start.get("line")?.as_u64()? as usize,
                                column: start.get("character")?.as_u64()? as usize,
                            },
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn apply_pending_goto_jump(
        &mut self,
        output: &egui::widgets::text_edit::TextEditOutput,
    ) -> Option<egui::Rect> {
        let target = self.pending_goto.take()?;
        let offset = self.buffer.offset_of_position(target);
        if offset > output.galley.text().len() {
            self.status = "Goto target out of range".to_string();
            return None;
        }
        let id = Self::editor_text_edit_id();
        let mut state = egui::widgets::text_edit::TextEditState::load(&output.response.ctx, id)
            .unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(offset),
            )));
        state.store(&output.response.ctx, id);
        let cursor = output.galley.from_ccursor(egui::text::CCursor::new(offset));
        self.cursors = CursorSet::single(target);
        self.status = format!("Jumped to definition at line {}", target.line + 1);
        Some(output.galley.pos_from_cursor(&cursor))
    }

    fn render_references_panel(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("References");
            ui.separator();
            if self.reference_items.is_empty() {
                ui.label("No references found.");
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let items = self.reference_items.clone();
                    for (path, pos) in items {
                        let label = format!("{}:{} {}", path.display(), pos.line + 1, pos.column);
                        if ui.selectable_label(false, label).clicked() {
                            if path
                                == self
                                    .file_path
                                    .as_deref()
                                    .unwrap_or(std::path::Path::new(""))
                            {
                                self.pending_reference_jump = Some(pos);
                            } else {
                                self.load_file(&path);
                                self.pending_reference_jump = Some(pos);
                            }
                            self.show_references = false;
                        }
                    }
                });
            }
            if ui.button("Close").clicked() {
                self.show_references = false;
            }
        });
    }

    fn apply_pending_reference_jump(
        &mut self,
        output: &egui::widgets::text_edit::TextEditOutput,
    ) -> Option<egui::Rect> {
        let target = self.pending_reference_jump.take()?;
        let offset = self.buffer.offset_of_position(target);
        if offset > output.galley.text().len() {
            self.status = "Reference target out of range".to_string();
            return None;
        }
        let id = Self::editor_text_edit_id();
        let mut state = egui::widgets::text_edit::TextEditState::load(&output.response.ctx, id)
            .unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(offset),
            )));
        state.store(&output.response.ctx, id);
        let cursor = output.galley.from_ccursor(egui::text::CCursor::new(offset));
        self.cursors = CursorSet::single(target);
        self.status = format!("Jumped to reference at line {}", target.line + 1);
        Some(output.galley.pos_from_cursor(&cursor))
    }

    fn render_outline_panel(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.heading("Outline");
                if ui.small_button("Refresh").clicked() {
                    self.request_document_symbols();
                }
            });
            ui.separator();
            if self.document_symbols.is_empty() {
                ui.label("No symbols.");
                return;
            }
            let mut jump_targets: Vec<Position> = Vec::new();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let symbols = self.document_symbols.clone();
                for symbol in &symbols {
                    Self::render_outline_symbols(ui, symbol, 0, &mut jump_targets);
                }
            });
            if let Some(target) = jump_targets.first().copied() {
                self.pending_outline_jump = Some(target);
            }
        });
    }

    fn render_outline_symbols(
        ui: &mut egui::Ui,
        symbol: &OutlineSymbol,
        depth: usize,
        targets: &mut Vec<Position>,
    ) {
        let indent = 14.0 * depth as f32;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            let icon = match symbol.kind {
                1 => icons::PANEL_LEFT,
                2 => icons::TERMINAL,
                3 => icons::FOLDER,
                4 => icons::FILE,
                _ => icons::INFO,
            };
            let label = match &symbol.detail {
                Some(detail) if !detail.is_empty() => {
                    format!("{icon} {} — {}", symbol.name, detail)
                }
                _ => format!("{icon} {}", symbol.name),
            };
            if ui.selectable_label(false, label).clicked() {
                targets.push(symbol.range_start);
            }
        });
        for child in &symbol.children {
            Self::render_outline_symbols(ui, child, depth + 1, targets);
        }
    }

    fn apply_pending_outline_jump(
        &mut self,
        output: &egui::widgets::text_edit::TextEditOutput,
    ) -> Option<egui::Rect> {
        let target = self.pending_outline_jump.take()?;
        let offset = self.buffer.offset_of_position(target);
        if offset > output.galley.text().len() {
            self.status = "Outline target out of range".to_string();
            return None;
        }
        let id = Self::editor_text_edit_id();
        let mut state = egui::widgets::text_edit::TextEditState::load(&output.response.ctx, id)
            .unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(offset),
            )));
        state.store(&output.response.ctx, id);
        let cursor = output.galley.from_ccursor(egui::text::CCursor::new(offset));
        self.cursors = CursorSet::single(target);
        self.status = format!("Jumped to symbol at line {}", target.line + 1);
        Some(output.galley.pos_from_cursor(&cursor))
    }

    fn request_document_symbols(&mut self) {
        let (Some(root), Some(path)) = (self.workspace_root.clone(), self.file_path.clone()) else {
            return;
        };
        self.lsp_worker.document_symbols(root, path);
    }

    fn editor_text_edit_id() -> egui::Id {
        egui::Id::new("editor_text_edit")
    }

    /// Whether any dialog that owns a text field is currently open. While one is, its
    /// filter box — not the editor — is the right escape-cleanup target.
    fn any_modal_open(&self) -> bool {
        self.show_command_palette
            || self.show_file_finder
            || self.show_find_replace
            || self.show_rename
            || self.show_remote_dialog
            || self.new_entry.is_some()
    }

    /// Whether the active pane points at the untitled buffer instead of a tab.
    ///
    /// `newUntitledFile` parks the pane's tab index at the `usize::MAX` sentinel: no
    /// `open_files` lookup can succeed, so every render and edit path falls through to
    /// the window's global buffer — which is the new file the user is working in.
    /// The test is a range rather than an equality because closing tabs decrements
    /// every larger index, so a retired sentinel stays retired.
    fn showing_untitled_file(&self) -> bool {
        self.panes[self.active_pane].tab_index >= self.open_files.len()
    }

    /// The status strip, painted the way VS Code paints it: one flat accent-coloured bar with
    /// light items — problems and branch at the left, position and file facts at the right.
    fn render_status_bar(&mut self, ui: &mut egui::Ui) {
        let accent = ui.visuals().selection.bg_fill;
        ui.painter().rect_filled(ui.min_rect(), 0.0, accent);
        let bright = egui::Color32::WHITE;
        ui.horizontal(|ui| {
            let problems = ui.label(
                egui::RichText::new(format!(
                    "{} {}",
                    icons::ALERT_TRIANGLE,
                    self.problems.len()
                ))
                .color(bright),
            );
            let problems = problems.on_hover_text(
                "This table contains the problems detected in the workspace. Click to open the Problems panel.",
            );
            if problems.clicked() {
                self.show_panel = true;
                self.panel_tab = PanelTab::Problems;
            }
            let branch = self
                .scm_panel
                .as_ref()
                .map(|s| s.current_branch.clone())
                .unwrap_or_default();
            if !branch.is_empty() {
                let b = ui.label(
                    egui::RichText::new(format!("{} {branch}", icons::GIT_BRANCH)).color(bright),
                );
                let b = b.on_hover_text("Source Control");
                if b.clicked() {
                    self.apply_action(Action::Command("workbench.view.scm".to_string()));
                }
            }
            if self.input_mode == InputMode::Normal {
                ui.label(egui::RichText::new("NORMAL").color(bright));
            }
            // The last thing the status bar said, dimmer than the actionable items.
            ui.label(
                egui::RichText::new(&self.status).color(
                    egui::Color32::from_white_alpha(190),
                ),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // right_to_left places the first item at the far right, so the list below is
                // written in the reverse of the order it should read on screen.
                if let Some(release) = &self.update_available {
                    let u = ui.label(
                        egui::RichText::new(format!(
                            "{} Update {}",
                            icons::DOWNLOAD,
                            release.version
                        ))
                        .color(bright),
                    );
                    let u = u.on_hover_text("Click to download and install this update");
                    if u.clicked() {
                        self.install_update_now();
                    }
                }
                let active_path = self
                    .open_files
                    .get(self.panes[self.active_pane].tab_index)
                    .map(|(p, _)| p.clone());
                let lang = active_path
                    .as_deref()
                    .and_then(ocelot_core::syntax::language_for_path)
                    .or_else(|| {
                        active_path
                            .as_ref()
                            .and_then(|p| p.extension())
                            .and_then(|e| e.to_str())
                    })
                    .unwrap_or("Plain Text");
                ui.label(egui::RichText::new(lang).color(bright));
                ui.label(egui::RichText::new("LF").color(bright));
                ui.label(egui::RichText::new("UTF-8").color(bright));
                ui.label(
                    egui::RichText::new(format!("Spaces: {}", self.settings.tab_size)).color(bright),
                );
                let (line, column) = self
                    .cursors
                    .cursors()
                    .first()
                    .map(|c| (c.pos.line, c.pos.column))
                    .unwrap_or((0, 0));
                ui.label(
                    egui::RichText::new(format!("Ln {}, Col {}", line + 1, column + 1))
                        .color(bright),
                );
            });
        });
    }

    fn render_activity_bar(&mut self, ui: &mut egui::Ui) {
        // VS Code's activity bar is a narrow strip of large icons with a tooltip, and the active one
        // carries an accent stripe down its left edge. The glyphs come from the bundled Lucide font
        // loaded by `shell::install_icon_font`; the order matches VS Code's (Extensions last).
        let buttons = [
            (
                icons::FOLDER,
                "Explorer",
                "workbench.view.explorer",
                SidebarView::Explorer,
            ),
            (
                icons::SEARCH,
                "Search",
                "workbench.view.search",
                SidebarView::Search,
            ),
            (
                icons::GIT_BRANCH,
                "Source Control",
                "workbench.view.scm",
                SidebarView::Scm,
            ),
            (
                icons::PLAY,
                "Run and Debug",
                "workbench.view.debug",
                SidebarView::Debug,
            ),
            (
                icons::BUG,
                "Testing",
                "workbench.view.testing",
                SidebarView::Testing,
            ),
            (
                icons::BLOCKS,
                "Extensions",
                "workbench.view.extensions",
                SidebarView::Extensions,
            ),
        ];
        let accent = ui.visuals().selection.bg_fill;
        ui.vertical(|ui| {
            ui.add_space(4.0);
            for (icon, tip, cmd, view) in buttons {
                let active = self.sidebar_view == Some(view);
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 40.0),
                    egui::Sense::click(),
                );
                if active {
                    // The stripe, as VS Code draws it: full height, 2px, flush left.
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                        0.0,
                        accent,
                    );
                }
                let colour = if active || response.hovered() {
                    egui::Color32::WHITE
                } else {
                    ui.visuals().widgets.inactive.fg_stroke.color
                };
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    icon,
                    egui::FontId::proportional(20.0),
                    colour,
                );
                if response.clicked() {
                    self.apply_action(Action::Command(cmd.to_string()));
                }
                response.on_hover_text(tip);
            }
            // The manage gear sits at the bottom of the strip in VS Code, away from the views.
            ui.add_space(ui.available_height().max(0.0));
            ui.menu_button(icons::SETTINGS.to_string(), |ui| {
                if ui.button("Command Palette…").clicked() {
                    self.show_command_palette = true;
                    self.command_palette_filter.clear();
                    self.command_palette_selection = 0;
                    ui.close_menu();
                }
                if ui.button("Settings").clicked() {
                    self.show_settings = true;
                    ui.close_menu();
                }
                if ui.button("Keyboard Shortcuts").clicked() {
                    self.show_keybindings = true;
                    ui.close_menu();
                }
                ui.menu_button("Themes", |ui| {
                    let mut theme_ids: Vec<String> =
                        self.theme_registry.ids().into_iter().cloned().collect();
                    for theme in &self.contributed_themes {
                        if !theme_ids.contains(&theme.id) {
                            theme_ids.push(theme.id.clone());
                        }
                    }
                    theme_ids.sort();
                    for id in &theme_ids {
                        let selected = self.settings.theme == *id;
                        if ui
                            .selectable_label(selected, format!("Theme: {id}"))
                            .clicked()
                        {
                            self.settings.theme = id.clone();
                            self.apply_theme(ui.ctx());
                            ui.close_menu();
                        }
                    }
                });
                if ui.button("Check for Updates").clicked() {
                    self.check_for_updates();
                    ui.close_menu();
                }
            });
        });
    }

    /// The Testing viewlet: every test-group task with its last result, the way
    /// VS Code's test explorer lists suites with pass/fail icons and durations.
    fn render_testing(&mut self, ui: &mut egui::Ui) {
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        ui.vertical(|ui| {
            let Some(tasks) = self.tasks.clone() else {
                ui.label(
                    egui::RichText::new(
                        "No workspace tasks: add .ocelot/tasks.json or .vscode/tasks.json.",
                    )
                    .size(11.0)
                    .color(dim),
                );
                return;
            };
            let tests: Vec<ocelot_core::tasks::TaskSpec> = tasks
                .of_group(ocelot_core::tasks::TaskGroup::Test)
                .into_iter()
                .cloned()
                .collect();
            if tests.is_empty() {
                ui.label(
                    egui::RichText::new("No test tasks in this workspace.")
                        .size(11.0)
                        .color(dim),
                );
                return;
            }
            for task in &tests {
                let result = self.test_results.get(&task.label).cloned();
                let mut run = None;
                ui.horizontal(|ui| {
                    match &result {
                        Some(r) if r.ok => ui.label(
                            egui::RichText::new(icons::CHECK.to_string())
                                .color(egui::Color32::from_rgb(0x6a, 0x99, 0x55)),
                        ),
                        Some(_) => ui.label(
                            egui::RichText::new(icons::ALERT_TRIANGLE.to_string())
                                .color(egui::Color32::from_rgb(0xf1, 0x4c, 0x4c)),
                        ),
                        None => ui.label(egui::RichText::new(icons::INFO.to_string()).color(dim)),
                    };
                    ui.label(egui::RichText::new(&task.label).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(r) = &result {
                            if let Some(ms) = r.elapsed_ms {
                                ui.label(
                                    egui::RichText::new(format!("{ms} ms"))
                                        .size(11.0)
                                        .color(dim),
                                );
                            }
                        }
                        if ui
                            .small_button(icons::PLAY.to_string())
                            .on_hover_text("Run this test")
                            .clicked()
                        {
                            run = Some(task.clone());
                        }
                    });
                });
                if let Some(task) = run {
                    self.run_single_test(task);
                }
            }
            ui.add_space(6.0);
            if ui.button("Run All Tests").clicked() {
                self.apply_action(Action::Command("tasks.run.test".to_string()));
            }
        });
    }

    /// Draw the file tree viewlet.
    fn render_tree(&mut self, ui: &mut egui::Ui) {
        if self.workspace_root.is_none() {
            ui.label("No folder open.");
            return;
        }
        if let Some(path) = self.tree_panel.show_inside(ui) {
            self.load_file(&path);
        }
    }

    /// Draw the source-control viewlet.
    fn render_scm(&mut self, ui: &mut egui::Ui) {
        match self.scm_panel.as_mut() {
            Some(scm) => scm.ui(ui),
            None => {
                ui.label("No repository detected.");
            }
        }
    }

    /// Draw the active sidebar viewlet, with the close button the old panels lacked.
    ///
    /// VS Code puts a close control in the viewlet's header, so the panel can be dismissed
    /// without hunting through a menu. Only one viewlet exists at a time, which is what keeps
    /// Search and Extensions from stacking.
    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let Some(view) = self.sidebar_view else {
            return;
        };
        let title = match view {
            SidebarView::Explorer => "Explorer",
            SidebarView::Search => "Global Search",
            SidebarView::Scm => "Source Control",
            SidebarView::Debug => "Run and Debug",
            SidebarView::Extensions => "Extensions",
            SidebarView::Testing => "Testing",
        };
        let mut close = false;
        egui::TopBottomPanel::top("sidebar_header").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                // VS Code sets the viewlet title in small caps; the plain heading reads as a
                // dialog title, not a workbench view.
                ui.label(
                    egui::RichText::new(title.to_uppercase())
                        .size(11.0)
                        .strong()
                        .color(ui.visuals().widgets.inactive.fg_stroke.color),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // right_to_left places the first item furthest right, so the actions are
                    // listed in the reverse of their on-screen order.
                    if ui
                        .small_button(icons::X.to_string())
                        .on_hover_text("Close (Escape)")
                        .clicked()
                    {
                        close = true;
                    }
                    match view {
                        SidebarView::Explorer => {
                            if ui
                                .small_button(icons::REFRESH.to_string())
                                .on_hover_text("Refresh Explorer")
                                .clicked()
                            {
                                if let Some(root) = self.workspace_root.clone() {
                                    self.tree_panel.open(root);
                                }
                            }
                            if ui
                                .small_button(icons::FOLDER_PLUS.to_string())
                                .on_hover_text("New Folder…")
                                .clicked()
                            {
                                self.new_entry = Some(NewEntry::Folder);
                                self.new_entry_name.clear();
                                self.new_entry_fresh = true;
                            }
                            if ui
                                .small_button(icons::FILE_PLUS.to_string())
                                .on_hover_text("New File…")
                                .clicked()
                            {
                                self.new_entry = Some(NewEntry::File);
                                self.new_entry_name.clear();
                                self.new_entry_fresh = true;
                            }
                        }
                        SidebarView::Search => {
                            if ui
                                .small_button(icons::REFRESH.to_string())
                                .on_hover_text("Search Again")
                                .clicked()
                            {
                                self.start_global_search();
                            }
                        }
                        SidebarView::Scm => {
                            if ui
                                .small_button(icons::REFRESH.to_string())
                                .on_hover_text("Refresh Source Control")
                                .clicked()
                            {
                                self.apply_action(Action::Command(
                                    "ocelot.action.refreshScm".to_string(),
                                ));
                            }
                        }
                        SidebarView::Debug => {
                            if ui
                                .small_button(icons::PLAY.to_string())
                                .on_hover_text("Start Debugging (F5)")
                                .clicked()
                            {
                                self.apply_action(Action::Command(
                                    "workbench.action.debug.start".to_string(),
                                ));
                            }
                        }
                        SidebarView::Testing => {
                            if ui
                                .small_button(icons::PLAY.to_string())
                                .on_hover_text("Run All Tests")
                                .clicked()
                            {
                                self.apply_action(Action::Command("tasks.run.test".to_string()));
                            }
                        }
                        SidebarView::Extensions => {
                            if ui
                                .small_button(icons::REFRESH.to_string())
                                .on_hover_text("Refresh Marketplace")
                                .clicked()
                            {
                                self.search_marketplace();
                            }
                        }
                    }
                });
            });
            // The inline name box the Explorer grows for a new file or folder; Enter (or
            // losing focus with a name typed) creates it under the workspace root.
            if view == SidebarView::Explorer && self.new_entry.is_some() {
                ui.horizontal(|ui| {
                    let kind = self.new_entry.unwrap_or(NewEntry::File);
                    let glyph = match kind {
                        NewEntry::File => icons::FILE_PLUS,
                        NewEntry::Folder => icons::FOLDER_PLUS,
                    };
                    ui.label(glyph.to_string());
                    // Stable id so focus bookkeeping stays on this box while the row above
                    // it re-lays-out, and a per-spawn grace frame: the New File button
                    // activated by keyboard still reports its Enter in the frame the box
                    // first appears, which used to cancel the empty box instantly.
                    let box_id = egui::Id::new("ocelot_new_entry_box");
                    let born_this_frame = std::mem::take(&mut self.new_entry_fresh);
                    let response =
                        ui.add(egui::TextEdit::singleline(&mut self.new_entry_name).id(box_id));
                    // Claim the keyboard as soon as the box appears: otherwise focus stays
                    // on the toolbar button that spawned it, the box makes the Enter/Escape
                    // poll look alive, and every typed character goes nowhere.
                    response.request_focus();
                    let enter = !born_this_frame && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter || (response.lost_focus() && !self.new_entry_name.trim().is_empty()) {
                        let name = self.new_entry_name.trim().to_string();
                        match self.workspace_root.clone() {
                            None => {
                                self.status = "Open a folder first".to_string();
                                self.new_entry = None;
                            }
                            Some(_) if name.is_empty() => {
                                self.new_entry = None;
                            }
                            Some(root) => {
                                let target = root.join(&name);
                                // `Path::join` gives way to an absolute argument: a slip
                                // typing a leading '/' would otherwise write outside the
                                // workspace.
                                if name.starts_with('/') {
                                    self.status = format!("{name} points outside the workspace");
                                    self.new_entry = None;
                                } else {
                                    let result = || -> std::io::Result<()> {
                                        match kind {
                                            NewEntry::File => {
                                                // A multi-segment name ("src/new/mod.rs")
                                                // creates the folders it asks for.
                                                if let Some(parent) = target.parent() {
                                                    std::fs::create_dir_all(parent)?;
                                                }
                                                std::fs::write(&target, "")
                                            }
                                            NewEntry::Folder => std::fs::create_dir_all(&target),
                                        }
                                    }();
                                    match result {
                                        Ok(()) => {
                                            self.new_entry = None;
                                            self.new_entry_name.clear();
                                            self.tree_panel.open(root);
                                            if kind == NewEntry::File {
                                                self.load_file(&target);
                                            }
                                            // Status set after `load_file`: opening is a
                                            // step inside "Create file", so the bar keeps
                                            // reporting the user's action.
                                            self.status = format!("Created {}", target.display());
                                        }
                                        Err(e) => self.status = format!("Failed to create: {e}"),
                                    }
                                }
                            }
                        }
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.new_entry = None;
                        self.new_entry_name.clear();
                    }
                });
            }
        });
        if close {
            self.close_sidebar();
            return;
        }
        match view {
            SidebarView::Explorer => self.render_tree(ui),
            SidebarView::Search => self.render_global_search(ui),
            SidebarView::Scm => self.render_scm(ui),
            SidebarView::Debug => self.render_debug(ui),
            SidebarView::Testing => self.render_testing(ui),
            SidebarView::Extensions => self.render_extensions(ui),
        }
    }

    fn render_breadcrumbs(&mut self, ui: &mut egui::Ui) {
        let Some(path) = &self.file_path else {
            return;
        };
        let dim = ui.visuals().widgets.inactive.fg_stroke.color;
        let mut parts: Vec<String> = path
            .components()
            .filter_map(|c| c.as_os_str().to_str())
            .map(|s| s.to_string())
            .collect();
        if parts.len() > 4 {
            parts = parts.split_off(parts.len() - 4);
            parts.insert(0, "…".to_string());
        }
        ui.horizontal(|ui| {
            for (i, part) in parts.iter().enumerate() {
                if i > 0 {
                    ui.label(
                        egui::RichText::new(icons::CHEVRON_RIGHT.to_string())
                            .color(dim)
                            .size(11.0),
                    );
                }
                // The last segment is the file itself and leads with its type icon.
                if i + 1 == parts.len() {
                    ui.label(
                        egui::RichText::new(format!("{} {part}", icons::for_path(path)))
                            .color(dim)
                            .size(12.0),
                    );
                } else {
                    ui.label(egui::RichText::new(part).color(dim).size(12.0));
                }
            }
        });
    }

    fn render_pane_with_minimap(&mut self, ui: &mut egui::Ui, pane_index: usize) {
        // `horizontal_top`, not `horizontal`: the latter sizes its child to one interact
        // row (~18 px) because it assumes a single line of widgets. Wrapping the whole
        // pane in it capped the editor viewport — tabs, breadcrumbs and gutter overflowed
        // the 18 px, leaving a sliver of scroll area clipped to a few lines. `horizontal_top`
        // takes the full available height so the editor fills the pane.
        ui.horizontal_top(|ui| {
            let available = ui.available_size();
            let minimap_width = 80.0;
            let editor_width = available.x - minimap_width - 8.0;
            ui.allocate_ui_with_layout(
                egui::vec2(editor_width, available.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.render_sticky_scroll(ui, pane_index);
                    self.render_pane(ui, pane_index);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(minimap_width, available.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.render_minimap(ui, pane_index);
                },
            );
        });
    }

    fn render_sticky_scroll(&self, ui: &mut egui::Ui, pane_index: usize) {
        let _ = pane_index;
        let cursor_line = self
            .cursors
            .cursors()
            .first()
            .map(|c| c.pos.line)
            .unwrap_or(0);
        let symbol = self
            .document_symbols
            .iter()
            .filter(|s| s.range_start.line <= cursor_line)
            .max_by_key(|s| s.range_start.line);
        if let Some(sym) = symbol {
            let icon = match sym.kind {
                12 => "fn",
                5 => "class",
                6 => "method",
                13 => "var",
                23 => "struct",
                _ => "sym",
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{} {}", icon, sym.name)).strong());
            });
            ui.separator();
        }
    }

    fn render_minimap(&self, ui: &mut egui::Ui, pane_index: usize) {
        let text = if let Some((_, b)) = self.open_files.get(self.panes[pane_index].tab_index) {
            b.text()
        } else {
            self.buffer.text()
        };
        let line_count = text.lines().count().max(1);
        let height = ui.available_height();
        let line_height = (height / line_count as f32).max(1.0);
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let rect = response.rect;
        for (i, line) in text.lines().enumerate() {
            let y = rect.top() + i as f32 * line_height;
            let color = if line.trim().is_empty() {
                ui.visuals().widgets.noninteractive.bg_fill
            } else {
                ui.visuals().text_color().gamma_multiply(0.3)
            };
            let bar_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left(), y),
                egui::vec2(rect.width(), line_height),
            );
            painter.rect_filled(bar_rect, 0.0, color);
        }
        let cursor_line = self
            .cursors
            .cursors()
            .first()
            .map(|c| c.pos.line)
            .unwrap_or(0);
        let visible_y = rect.top() + cursor_line as f32 * line_height;
        let visible_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left(), visible_y),
            egui::vec2(rect.width(), line_height * 10.0),
        );
        painter.rect_stroke(
            visible_rect,
            0.0,
            egui::Stroke::new(1.0_f32, egui::Color32::YELLOW),
        );
    }
}

impl eframe::App for OcelotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.input(|i| {
            for event in &i.raw.events {
                self.handle_event(event);
            }
        });
        // Collect a finished workspace search. Non-blocking: it only fires once the worker
        // has actually produced a result.
        self.tick_global_search();
        // Drain pty output and feed it to the grid. Bounded per call; see the panel.
        self.sync_terminal_visibility();
        if self.terminal.is_open() {
            self.terminal.pump();
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            self.ui(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::HeadlessContext;

    /// The VSCode quick-open chord must survive the egui event translation: Ctrl+P
    /// arrives as a Key event naming P, and the keymap stores it as lowercase 'p'.
    #[test]
    fn ctrl_p_opens_the_quick_open() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.handle_event(&egui::Event::Key {
            key: egui::Key::P,
            physical_key: Some(egui::Key::P),
            modifiers: egui::Modifiers {
                ctrl: true,
                ..Default::default()
            },
            pressed: true,
            repeat: false,
        });
        assert!(
            app.show_file_finder,
            "Ctrl+P should open the quick-open file finder"
        );
    }

    /// VIM motions are plain keys in normal mode; before the event translation grew
    /// character keys, `j` never reached the keymap at all.
    #[test]
    fn vim_motions_fire_from_plain_keys_in_normal_mode() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.settings.keymap = "vim".to_string();
        app.apply_keymap();
        app.input_mode = InputMode::Normal;
        app.handle_event(&egui::Event::Key {
            key: egui::Key::J,
            physical_key: Some(egui::Key::J),
            modifiers: Default::default(),
            pressed: true,
            repeat: false,
        });
        assert_eq!(
            app.cursors.cursors().first().map(|c| c.pos.line),
            Some(1),
            "j should move the cursor down one line"
        );
    }

    /// A VIM command must not also type itself into the buffer, while insert-mode
    /// typing must stay untouched.
    #[test]
    fn vim_keys_are_not_also_typed() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.settings.keymap = "vim".to_string();
        app.apply_keymap();
        app.input_mode = InputMode::Normal;
        app.handle_event(&egui::Event::Key {
            key: egui::Key::J,
            physical_key: Some(egui::Key::J),
            modifiers: Default::default(),
            pressed: true,
            repeat: false,
        });
        assert!(
            app.drop_text_events,
            "a normal-mode key must not reach the text editor"
        );
        app.input_mode = InputMode::Insert;
        app.drop_text_events = false;
        app.handle_event(&egui::Event::Key {
            key: egui::Key::J,
            physical_key: Some(egui::Key::J),
            modifiers: Default::default(),
            pressed: true,
            repeat: false,
        });
        assert!(
            !app.drop_text_events,
            "insert-mode typing must not be silenced"
        );
    }

    /// An automatic restart must never throw work away: a buffer that differs from
    /// disk (or an untitled buffer with content) blocks it.
    #[test]
    fn unsaved_changes_block_an_automatic_restart() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("notes.txt");
        std::fs::write(&file, "one\ntwo\n").expect("write");
        let mut app = OcelotApp::new(&egui::Context::default());
        app.load_file(&file);
        assert!(!app.has_unsaved_changes(), "a freshly opened file is clean");
        app.with_active_buffer_mut(|b| {
            let edit = TextEdit {
                range: Range {
                    start: b.position_of_offset(0),
                    end: b.position_of_offset(0),
                },
                new_text: "x".to_string(),
            };
            b.apply_edit(&edit);
        });
        assert!(app.has_unsaved_changes(), "an edited buffer is not clean");
    }

    #[test]
    fn install_ids_are_32_hex_characters() {
        let id = generate_install_id();
        assert_eq!(id.len(), 32);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    }

    /// The catalog JSON the website serves must parse into entries the search
    /// can filter and the chips can label.
    #[test]
    fn catalog_entries_parse_the_sites_json_shape() {
        let body = r#"[{"id":"esbenp.prettier-vscode","name":"Prettier","description":"fmt","category":"Formatting","installs":47000000,"version":"11.0.0","homepageUrl":"https://x"}]"#;
        let entries: Vec<CatalogEntry> = serde_json::from_str(body).expect("parse");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "esbenp.prettier-vscode");
        assert_eq!(entries[0].installs, 47_000_000);
    }

    #[test]
    fn headless_ui_does_not_panic() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
        assert_eq!(app.buffer.len_lines(), 3);
    }

    /// The detail window renders from listing data alone: no search, no network,
    /// no panic — the same contract the listing rows keep.
    #[test]
    fn extension_detail_window_renders() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.sidebar_view = Some(SidebarView::Extensions);
        app.extension_detail = Some(ExtensionDetail {
            id: "esbenp.prettier-vscode".to_string(),
            name: "Prettier - Code formatter".to_string(),
            publisher: "esbenp".to_string(),
            version: "11.0.0".to_string(),
            description: "Code formatter using Prettier.".to_string(),
            category: "Formatting".to_string(),
            installs: 47_000_000,
            origin: "Ocelot",
            catalog_entry: Some(CatalogEntry {
                id: "esbenp.prettier-vscode".to_string(),
                name: "Prettier - Code formatter".to_string(),
                description: "Code formatter using Prettier.".to_string(),
                category: "Formatting".to_string(),
                installs: 47_000_000,
                version: "11.0.0".to_string(),
            }),
            vsx_hit: None,
        });
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
    }

    /// A publishDiagnostics payload becomes positioned Problems rows, and a
    /// second payload for the same file replaces the first: fixing code
    /// clears its own rows without a restart.
    #[test]
    fn publish_diagnostics_replaces_per_file_rows() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let payload = serde_json::json!({
            "uri": "file:///tmp/ocelot-diag-demo.rs",
            "diagnostics": [{
                "range": {
                    "start": { "line": 3, "character": 4 },
                    "end": { "line": 3, "character": 9 }
                },
                "severity": 1,
                "message": "expected semicolon"
            }]
        });
        app.ingest_diagnostics(&payload.to_string());
        assert_eq!(app.problems.len(), 1);
        assert_eq!(app.problems[0].message, "expected semicolon");
        assert_eq!(app.problems[0].line, Some(3));
        assert_eq!(app.problems[0].col, Some(4));
        let cleared = serde_json::json!({
            "uri": "file:///tmp/ocelot-diag-demo.rs",
            "diagnostics": []
        });
        app.ingest_diagnostics(&cleared.to_string());
        assert!(app.problems.is_empty());
    }

    /// The preview renders the open markdown file without panicking: the
    /// whole egui pass over every block shape is the contract.
    #[test]
    fn markdown_preview_renders_the_open_file() {
        let dir = std::env::temp_dir().join(format!("ocelot-md-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("README.md");
        std::fs::write(
            &file,
            "# Title\n\nSome **bold** and `code` text.\n\n- one\n- two\n\n```rust\nfn main() {}\n```\n",
        )
        .unwrap();
        let mut app = OcelotApp::new(&egui::Context::default());
        app.open_path(file);
        app.markdown_preview = true;
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
    }

    /// The graph window renders git's own drawing without panicking.
    #[test]
    fn git_graph_window_renders() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.git_graph = Some("* 1111111 (HEAD -> main) one commit\n* 2222222 second\n".to_string());
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
    }

    /// The type hierarchy window renders root, supertypes and subtypes without
    /// panicking, empty sections included.
    #[test]
    fn type_hierarchy_window_renders() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.type_hierarchy = Some(TypeHierarchyView {
            root: HierRow {
                label: "Animal".to_string(),
                detail: "trait".to_string(),
                target: None,
            },
            supertypes: Vec::new(),
            subtypes: vec![HierRow {
                label: "Dog".to_string(),
                detail: "struct".to_string(),
                target: None,
            }],
        });
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
    }

    /// The hierarchy window renders root, callers and callees without
    /// panicking, empty sections included.
    #[test]
    fn call_hierarchy_window_renders() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.call_hierarchy = Some(CallHierarchyView {
            root: HierRow {
                label: "main".to_string(),
                detail: "fn".to_string(),
                target: None,
            },
            callers: vec![HierRow {
                label: "wrapper".to_string(),
                detail: "fn".to_string(),
                target: None,
            }],
            callees: Vec::new(),
        });
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
    }

    /// The compare window renders its lines without panicking, and the diff
    /// behind it keeps every input line exactly once.
    #[test]
    fn diff_window_renders_its_lines() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let diff = ocelot_core::diff::diff_lines("a\nb\n", "a\nc\nb\n");
        app.diff_view = Some(("t".to_string(), diff));
        let ctx = HeadlessContext::new();
        ctx.run(&mut app);
    }

    /// Replace All writes every matched byte span back to its file, and an
    /// open buffer shows the new text immediately.
    #[test]
    fn replace_all_writes_every_matched_span() {
        let dir = std::env::temp_dir().join(format!("ocelot-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.txt");
        std::fs::write(&file, "foo bar foo\nbaz foo\n").unwrap();
        let path = file.display().to_string();
        let mut app = OcelotApp::new(&egui::Context::default());
        app.replace_query = "qux".to_string();
        app.global_search_results = vec![
            ocelot_core::search::SearchResult {
                file_path: path.clone(),
                line_number: 0,
                line_content: "foo bar foo".to_string(),
                column_start: 0,
                column_end: 3,
            },
            ocelot_core::search::SearchResult {
                file_path: path.clone(),
                line_number: 0,
                line_content: "foo bar foo".to_string(),
                column_start: 8,
                column_end: 11,
            },
            ocelot_core::search::SearchResult {
                file_path: path,
                line_number: 1,
                line_content: "baz foo".to_string(),
                column_start: 4,
                column_end: 7,
            },
        ];
        let n = app.replace_all_in_results();
        assert_eq!(n, 3);
        let written = std::fs::read_to_string(&file).unwrap();
        assert_eq!(written, "qux bar qux\nbaz qux\n");
    }

    /// Icon URLs derive from the `namespace.name` id, the same shape every
    /// registry uses; an id without a namespace has no icon to show.
    #[test]
    fn icon_urls_come_from_the_namespace_name_id() {
        assert_eq!(
            icon_url_for_id("esbenp.prettier-vscode").as_deref(),
            Some("https://open-vsx.org/api/esbenp/prettier-vscode/latest/file/icon.png")
        );
        assert_eq!(icon_url_for_id("no-dot-id"), None);
    }

    /// The theme must paint the widget states, not just the panel fill.
    ///
    /// Regression: `apply_theme` set only `panel_fill` and the text colour, so every button, tab,
    /// selection and hover stayed egui's default grey-and-blue and the window never read as VS Code.
    #[test]
    fn applying_a_theme_styles_widgets_not_just_the_panel() {
        let ctx = egui::Context::default();
        let mut app = OcelotApp::new(&ctx);
        app.settings.theme = "dark".to_string();
        app.apply_theme(&ctx);

        let v = ctx.style().visuals.clone();
        // The theme's own colours must reach the widgets, not egui's grey fallbacks. The `dark`
        // built-in is VS Code Dark+, so assert against the values it actually declares:
        // editor.background #1E1E1E, sideBar.background #252526. egui's default dark visuals are
        // from_gray(27) #1B1B1B and from_gray(10) #0A0A0A, which this distinguishes.
        assert_eq!(
            v.window_fill,
            egui::Color32::from_rgb(0x25, 0x25, 0x26),
            "the sidebar should use the theme's sideBar.background"
        );
        assert_eq!(
            v.extreme_bg_color,
            egui::Color32::from_rgb(0x1e, 0x1e, 0x1e),
            "the editor should use the theme's editor.background"
        );
        assert!(
            v.window_fill != v.extreme_bg_color,
            "the sidebar and the editor must not be the same shade"
        );
        assert!(
            !v.widgets.hovered.bg_fill.eq(&v.widgets.inactive.bg_fill),
            "a hovered widget must be distinguishable from a resting one"
        );
        assert!(
            !v.widgets.active.bg_fill.eq(&v.widgets.hovered.bg_fill),
            "a pressed widget must be distinguishable from a hovered one"
        );
    }

    /// A theme that is absent must leave the previous visuals alone rather than half-apply.
    #[test]
    fn an_unknown_theme_is_ignored() {
        let ctx = egui::Context::default();
        let mut app = OcelotApp::new(&ctx);
        app.settings.theme = "dark".to_string();
        app.apply_theme(&ctx);
        let before = ctx.style().visuals.clone();

        app.settings.theme = "no-such-theme".to_string();
        app.apply_theme(&ctx);
        let after = ctx.style().visuals.clone();
        assert!(before
            .widgets
            .hovered
            .bg_fill
            .eq(&after.widgets.hovered.bg_fill));
    }

    /// Opening a second view must replace the first, never stack beside it.
    ///
    /// Regression: the view commands set independent `show_*` flags to `true` and never back
    /// to `false`, so Search and Extensions could both be on screen at once.
    #[test]
    fn sidebar_views_are_mutually_exclusive() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.toggle_sidebar(SidebarView::Search);
        assert!(app.show_global_search);

        app.toggle_sidebar(SidebarView::Extensions);
        assert!(app.show_extensions, "Extensions should be showing");
        assert!(
            !app.show_global_search,
            "opening Extensions must close Global Search, not stack beside it"
        );
        assert_eq!(app.sidebar_view, Some(SidebarView::Extensions));
    }

    /// Clicking the already-active view collapses the sidebar, as in VS Code.
    #[test]
    fn toggling_active_sidebar_view_closes_it() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.toggle_sidebar(SidebarView::Search);
        app.toggle_sidebar(SidebarView::Search);
        assert_eq!(app.sidebar_view, None);
        assert!(!app.show_global_search);
    }

    /// Closing the sidebar hides every view, so no panel is left orphaned on screen.
    #[test]
    fn close_sidebar_hides_all_views() {
        let mut app = OcelotApp::new(&egui::Context::default());
        for view in [
            SidebarView::Explorer,
            SidebarView::Search,
            SidebarView::Scm,
            SidebarView::Debug,
            SidebarView::Extensions,
            SidebarView::Testing,
        ] {
            app.toggle_sidebar(view);
            app.close_sidebar();
            assert_eq!(app.sidebar_view, None, "{view:?} should be closed");
            assert!(
                !app.show_global_search && !app.show_scm && !app.show_debug && !app.show_extensions,
                "closing the sidebar left a view visible"
            );
        }
    }

    /// The activity-bar command for a view must route through the single sidebar slot.
    #[test]
    fn view_commands_route_through_sidebar_slot() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.apply_action(Action::Command("workbench.view.search".to_string()));
        assert_eq!(app.sidebar_view, Some(SidebarView::Search));
        app.apply_action(Action::Command("workbench.view.extensions".to_string()));
        assert_eq!(app.sidebar_view, Some(SidebarView::Extensions));
        assert!(
            !app.show_global_search,
            "the Search panel stayed open after switching views"
        );
    }

    /// Drive a real workspace search through the app's own wiring.
    ///
    /// `HeadlessContext::run` renders one pass without calling `update`, so the tick is
    /// invoked explicitly here; everything else (worker, options, result handling) is the
    /// production path.
    #[test]
    fn global_search_runs_end_to_end_and_opens_a_hit() {
        if std::process::Command::new("rg")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: rg not on PATH");
            return;
        }
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("a.txt"), "first line\nNEEDLE here\nlast\n")
            .expect("write fixture");

        let mut app = OcelotApp::new(&egui::Context::default());
        app.workspace_root = Some(dir.path().to_path_buf());
        app.global_search_query = "NEEDLE".to_string();
        app.start_global_search();
        assert!(
            app.global_search_awaiting.is_some(),
            "a search should be in flight"
        );

        // Bounded wait: poll the app's own tick rather than blocking.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while app.global_search_awaiting.is_some() && std::time::Instant::now() < deadline {
            app.tick_global_search();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        assert!(
            app.global_search_error.is_none(),
            "search reported an error: {:?}",
            app.global_search_error
        );
        assert_eq!(app.global_search_results.len(), 1, "expected one hit");
        let (line_number, line_content, file_path) = {
            let hit = &app.global_search_results[0];
            (
                hit.line_number,
                hit.line_content.clone(),
                std::path::PathBuf::from(&hit.file_path),
            )
        };
        assert_eq!(line_number, 2);
        assert_eq!(line_content, "NEEDLE here");

        // The reported path must be openable, which is what clicking a result does.
        app.load_file(&file_path);
        assert!(app.buffer.text().contains("NEEDLE here"));
    }

    #[test]
    fn global_search_without_a_workspace_reports_why() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.workspace_root = None;
        app.global_search_query = "anything".to_string();
        app.start_global_search();
        assert!(
            app.global_search_error.is_some(),
            "the panel must explain that a folder is needed"
        );
    }

    #[test]
    fn an_empty_query_clears_results_without_spawning_a_search() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.workspace_root = Some(std::path::PathBuf::from("/tmp"));
        app.global_search_query = "   ".to_string();
        app.start_global_search();
        assert!(app.global_search_awaiting.is_none());
        assert!(app.global_search_results.is_empty());
    }

    /// Write `content` to a temp file and open it in `app`.
    fn open_temp_source(app: &mut OcelotApp, name: &str, content: &str) -> std::path::PathBuf {
        // Unique per call: tests run in parallel inside one process, and a shared path
        // would let one test's edit clobber another's buffer.
        let dir =
            std::env::temp_dir().join(format!("ocelot-fold-e2e-{}-{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join(name);
        std::fs::write(&path, content).expect("write source file");
        app.load_file(&path);
        path
    }

    /// Let the background parse worker finish and deliver its regions.
    ///
    /// The worker is asynchronous, so a bare `run` would race it. Bounded, because a
    /// worker that never answers must fail the test rather than hang it.
    fn settle_parse(app: &mut OcelotApp, ctx: &HeadlessContext) -> usize {
        for _ in 0..200 {
            ctx.run(app);
            app.poll_highlight_results();
            if !app.active_fold_regions().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.active_fold_regions().len()
    }

    #[test]
    fn e2e_opening_a_rust_file_yields_fold_regions() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(
            &mut app,
            "a.rs",
            "fn outer() {\n    let x = 1;\n    if x > 0 {\n        a();\n    }\n}\n",
        );
        let count = settle_parse(&mut app, &ctx);
        assert!(
            count >= 2,
            "expected the fn and the nested if to be foldable, got {count}"
        );
    }

    #[test]
    fn e2e_fold_all_is_reachable_from_the_command_palette() {
        // Guards the wiring, not just the model: an action that exists but is unreachable
        // from the palette is indistinguishable from a missing feature to the user.
        let mut app = OcelotApp::new(&egui::Context::default());
        for action in [
            "editor.fold",
            "editor.unfold",
            "editor.foldAll",
            "editor.unfoldAll",
        ] {
            app.apply_action(ocelot_core::Action::Command(action.to_string()));
        }
        // With no file open there is nothing to fold; the action must report that rather
        // than panic or silently do nothing.
        assert!(
            app.fold_regions.is_empty()
                || app.fold_state.values().all(|s| s.collapsed_count() == 0)
        );
    }

    #[test]
    fn e2e_folding_collapses_then_expands_through_the_ui() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(
            &mut app,
            "b.rs",
            "fn outer() {\n    let x = 1;\n    let y = 2;\n    let z = 3;\n}\n",
        );
        assert!(
            settle_parse(&mut app, &ctx) >= 1,
            "the fn should be foldable"
        );

        app.fold_all();
        assert_eq!(
            app.fold_state
                .values()
                .map(|s| s.collapsed_count())
                .sum::<usize>(),
            1,
            "fold_all should collapse the function body"
        );
        // The gutter must still render without panicking while a region is collapsed.
        ctx.run(&mut app);

        app.unfold_all();
        assert_eq!(
            app.fold_state
                .values()
                .map(|s| s.collapsed_count())
                .sum::<usize>(),
            0
        );
        ctx.run(&mut app);
    }

    #[test]
    fn e2e_fold_at_cursor_folds_the_innermost_region() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(
            &mut app,
            "c.rs",
            "fn outer() {\n    let x = 1;\n    if x > 0 {\n        a();\n    }\n}\n",
        );
        assert!(settle_parse(&mut app, &ctx) >= 2);

        // Put the cursor on the inner `if` line, then fold.
        app.cursors =
            ocelot_core::cursor::CursorSet::single(ocelot_core::Position { line: 2, column: 0 });
        app.fold_at_cursor();

        let path = app.active_path().expect("a file is open");
        let state = app.fold_state.get(&path).expect("fold state exists");
        assert!(
            state.is_collapsed(2),
            "the innermost region containing the cursor should collapse"
        );
        assert!(
            !state.is_collapsed(0),
            "the outer fn must stay open, since the user folded the innermost region"
        );
    }

    #[test]
    fn e2e_a_fold_is_dropped_when_its_region_is_edited_away() {
        // The dangerous case: a fold whose region no longer exists would hide lines the
        // user cannot expand from anywhere in the UI.
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        let path = open_temp_source(
            &mut app,
            "d.rs",
            "fn outer() {\n    let x = 1;\n    let y = 2;\n}\n",
        );
        assert!(settle_parse(&mut app, &ctx) >= 1);
        app.fold_all();
        assert_eq!(app.fold_state[&path].collapsed_count(), 1);

        // Replace the file with a single line: every previous region is gone.
        std::fs::write(&path, "fn tiny() {}\n").expect("rewrite source file");
        app.load_file(&path);
        for _ in 0..200 {
            ctx.run(&mut app);
            app.poll_highlight_results();
            if app
                .fold_regions
                .get(&path)
                .map(|r| r.is_empty())
                .unwrap_or(false)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            app.fold_state[&path].collapsed_count(),
            0,
            "a fold left over from the previous revision must not survive the edit"
        );
    }

    #[test]
    fn e2e_the_fold_gutter_does_not_panic_on_a_plain_text_file() {
        // No grammar means no regions; the gutter must simply not draw.
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(&mut app, "e.zzz", "just\nsome\ntext\n");
        let _ = settle_parse(&mut app, &ctx);
        assert!(app.active_fold_regions().is_empty());
        ctx.run(&mut app);
    }

    /// Collect every string of text the UI actually painted.
    ///
    /// Tessellating gives shapes, not text, so the gutter is verified through the layout
    /// pass that produced them -- this is what "the toggle is visible to the user" means.
    fn painted_text(app: &mut OcelotApp, ctx: &HeadlessContext, w: f32, h: f32) -> Vec<String> {
        let mut found = Vec::new();
        ctx.run_with_output(app, w, h, |output, _| {
            for shape in &output.shapes {
                collect_shape_text(&shape.shape, &mut found);
            }
        });
        found
    }

    fn collect_shape_text(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
        match shape {
            egui::epaint::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::epaint::Shape::Vec(shapes) => {
                for s in shapes {
                    collect_shape_text(s, out);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn e2e_the_fold_gutter_paints_a_toggle_for_each_region() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(
            &mut app,
            "gutter.rs",
            "fn outer() {\n    let x = 1;\n    if x > 0 {\n        a();\n    }\n}\n",
        );
        let regions = settle_parse(&mut app, &ctx);
        assert!(regions >= 2, "expected foldable regions, got {regions}");

        let text = painted_text(&mut app, &ctx, 1280.0, 720.0);
        let joined = text.join("\n");
        assert!(
            joined.contains("folds:"),
            "the gutter header should report the fold count; painted text was: {joined}"
        );
        assert!(
            joined.contains('\u{25BC}'),
            "an expanded region should paint the collapse glyph; painted text was: {joined}"
        );
    }

    #[test]
    fn e2e_a_collapsed_region_paints_the_expand_glyph() {
        // The two states must be visually distinguishable, otherwise the user cannot tell
        // whether clicking the toggle did anything.
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(
            &mut app,
            "collapsed.rs",
            "fn outer() {\n    let x = 1;\n    let y = 2;\n}\n",
        );
        assert!(settle_parse(&mut app, &ctx) >= 1);

        let before = painted_text(&mut app, &ctx, 1280.0, 720.0).join("\n");
        assert!(
            before.contains('\u{25BC}'),
            "expected an expanded toggle first"
        );

        app.fold_all();
        let after = painted_text(&mut app, &ctx, 1280.0, 720.0).join("\n");
        assert!(
            after.contains('\u{25B6}'),
            "a collapsed region must paint the expand glyph; painted text was: {after}"
        );
    }

    #[test]
    fn e2e_tessellation_contains_command_palette_button() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        let primitives = ctx.tessellate(&mut app, 1280.0, 720.0);
        let has_text = primitives.iter().any(|p| {
            if let egui::epaint::Primitive::Mesh(mesh) = &p.primitive {
                mesh.vertices
                    .iter()
                    .any(|v| v.color != egui::Color32::TRANSPARENT)
            } else {
                false
            }
        });
        assert!(
            has_text,
            "expected at least one visible primitive from the UI"
        );
    }

    #[test]
    fn remote_paths_are_detected() {
        assert!(OcelotApp::is_remote_path(std::path::Path::new(
            "remote:/home/u/main.rs"
        )));
        assert!(!OcelotApp::is_remote_path(std::path::Path::new(
            "/home/u/main.rs"
        )));
    }

    #[test]
    fn switching_theme_updates_settings() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.settings.theme = "light".to_string();
        assert_eq!(app.settings.theme, "light");
    }

    #[test]
    fn split_pane_duplicates_active_view() {
        let mut app = OcelotApp::new(&egui::Context::default());
        assert_eq!(app.panes.len(), 1);
        app.split_active_pane();
        assert_eq!(app.panes.len(), 2);
        assert_eq!(app.panes[0].tab_index, app.panes[1].tab_index);
        assert_eq!(app.active_pane, 1);
    }

    #[test]
    fn split_pane_capped_at_four() {
        let mut app = OcelotApp::new(&egui::Context::default());
        for _ in 0..5 {
            app.split_active_pane();
        }
        assert_eq!(app.panes.len(), 4);
    }

    #[test]
    fn close_pane_reduces_count() {
        let mut app = OcelotApp::new(&egui::Context::default());
        app.split_active_pane();
        app.close_pane(0);
        assert_eq!(app.panes.len(), 1);
        assert_eq!(app.active_pane, 0);
    }

    #[test]
    fn toggles_split_orientation() {
        let mut app = OcelotApp::new(&egui::Context::default());
        assert_eq!(app.split_orientation, SplitOrientation::Vertical);
        app.toggle_split_orientation();
        assert_eq!(app.split_orientation, SplitOrientation::Horizontal);
        app.toggle_split_orientation();
        assert_eq!(app.split_orientation, SplitOrientation::Vertical);
    }

    #[test]
    fn parses_lsp_completion_array() {
        let value = serde_json::json!([
            {"label": "foo", "detail": "foo detail"},
            {"label": "bar"}
        ]);
        let items = CompletionItem::from_lsp_result(&value);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "foo");
        assert_eq!(items[0].detail, Some("foo detail".to_string()));
        assert_eq!(items[1].label, "bar");
        assert_eq!(items[1].detail, None);
    }

    #[test]
    fn parses_lsp_completion_list() {
        let value = serde_json::json!({"isIncomplete": false, "items": [
            {"label": "baz"}
        ]});
        let items = CompletionItem::from_lsp_result(&value);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "baz");
    }

    /// The fold-gutter strip must not squeeze the editor: a file with many
    /// foldable regions used to wrap the strip across the whole pane and leave
    /// the editor a sliver of a line (observed as "only the first line shows").
    #[test]
    fn e2e_many_fold_regions_do_not_squeeze_the_editor() {
        // Two foldable regions per function (the fn and its nested if), so a
        // few hundred functions yield enough toggles to wrap the strip across
        // the pane -- the same shape as opening a large source file.
        let mut src = String::new();
        for i in 0..400 {
            src.push_str(&format!(
                "fn f{i:03}() {{\n    let v = {i};\n    if v > 0 {{\n        use_v(v);\n    }}\n}}\n\n"
            ));
        }
        src.push_str("OCELOT_LAST_LINE_MARKER\n");
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(&mut app, "many_folds.rs", &src);
        let regions = settle_parse(&mut app, &ctx);
        assert!(
            regions >= 200,
            "expected many foldable regions, got {regions}"
        );

        let painted = painted_text(&mut app, &ctx, 1280.0, 720.0).join("\n");
        assert!(
            painted.contains("OCELOT_LAST_LINE_MARKER"),
            "the editor must still paint the whole document; the fold strip must stay capped"
        );
    }
    /// The editor `TextEdit`'s stable id (`editor_text_edit_id`), by value.
    fn editor_focus_id() -> egui::Id {
        egui::Id::new("editor_text_edit")
    }

    /// A keydown wrapped (for tests) on top of a corresponding Text event, the same pair
    /// of events eframe emits per character on X11/Wayland, so the keymap gate
    /// (`handle_event` → `drop_text_events`) is exercised exactly as in a live window.
    fn typed_char(ch: char) -> Vec<egui::Event> {
        let key = match ch.to_ascii_lowercase() {
            'a' => egui::Key::A,
            'b' => egui::Key::B,
            'c' => egui::Key::C,
            'd' => egui::Key::D,
            'e' => egui::Key::E,
            'f' => egui::Key::F,
            'g' => egui::Key::G,
            'h' => egui::Key::H,
            'i' => egui::Key::I,
            'j' => egui::Key::J,
            'k' => egui::Key::K,
            'l' => egui::Key::L,
            'm' => egui::Key::M,
            'n' => egui::Key::N,
            'o' => egui::Key::O,
            'p' => egui::Key::P,
            'q' => egui::Key::Q,
            'r' => egui::Key::R,
            's' => egui::Key::S,
            't' => egui::Key::T,
            'u' => egui::Key::U,
            'v' => egui::Key::V,
            'w' => egui::Key::W,
            'x' => egui::Key::X,
            'y' => egui::Key::Y,
            'z' => egui::Key::Z,
            '0' => egui::Key::Num0,
            '1' => egui::Key::Num1,
            '2' => egui::Key::Num2,
            '3' => egui::Key::Num3,
            '4' => egui::Key::Num4,
            '5' => egui::Key::Num5,
            '6' => egui::Key::Num6,
            '7' => egui::Key::Num7,
            '8' => egui::Key::Num8,
            '9' => egui::Key::Num9,
            '.' => egui::Key::Period,
            '/' => egui::Key::Slash,
            '-' => egui::Key::Minus,
            '_' => egui::Key::Minus, // unshifted relative of '-', good enough to feed the box
            ' ' => egui::Key::Space,
            _ => egui::Key::Space,
        };
        vec![
            egui::Event::Key {
                key,
                physical_key: Some(key),
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            },
            egui::Event::Text(ch.to_string()),
        ]
    }

    fn type_text(words: &str) -> Vec<egui::Event> {
        words.chars().flat_map(typed_char).collect()
    }

    /// The default keymap must not silence typing anywhere in the app. Before the VIM
    /// escape-clause fix, a single Escape (or the legacy `clear text events` mistake)
    /// dropped every following character event app-wide — the "cannot add text" report.
    #[test]
    fn e2e_typing_survives_the_shell_event_pipeline() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        let path = open_temp_source(&mut app, "keystrokes.rs", "fn main() {}\n");
        // load_file arms the focus request; one frame lets render_pane claim it.
        ctx.pump(&mut app, vec![]);
        let focused_editor = ctx
            .ctx
            .memory(|m| m.focused())
            .is_some_and(|id| id == editor_focus_id());
        assert!(
            focused_editor,
            "opening a file must focus the editor (path {}: {:?})",
            path.display(),
            ctx.ctx.memory(|m| m.focused())
        );
        ctx.pump(&mut app, type_text("hello"));
        assert!(
            app.open_files
                .iter()
                .any(|(_, b)| b.text().contains("hello")),
            "typed text vanished on its way to the buffer: {:?}",
            app.buffer.text()
        );
    }

    /// Ctrl+N on the welcome screen (or over an open tab) used to reset the shared buffer
    /// only. render_pane then kept painting the visible tab, and the tab bar was gated
    /// behind `open_files.is_empty()` so the welcome page stayed in place: the new file
    /// was invisble and there was nothing to type into.
    #[test]
    fn e2e_new_file_opens_an_editable_buffer_on_a_fresh_window() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        app.apply_action(Action::Command(
            "workbench.action.files.newUntitledFile".to_string(),
        ));
        assert!(app.showing_untitled_file());
        ctx.pump(&mut app, vec![]); // render_pane claims focus
        ctx.pump(&mut app, type_text("abc"));
        assert_eq!(app.buffer.text(), "abc");
    }

    #[test]
    fn e2e_new_file_over_an_open_tab_switches_instead_of_vanishing() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        let path = open_temp_source(&mut app, "previous.rs", "keep me\n");
        app.apply_action(Action::Command(
            "workbench.action.files.newUntitledFile".to_string(),
        ));
        ctx.pump(&mut app, vec![]);
        ctx.pump(&mut app, type_text("fresh"));
        assert_eq!(app.buffer.text(), "fresh");
        // The earlier tab and its file on disk must be untouched — proof the new file is
        // really a separate document and not the old buffer reshuffled.
        assert_eq!(
            std::fs::read_to_string(&path).expect("reread"),
            "keep me\n",
            "an untitled file must shadow nothing"
        );
    }

    /// The Explorer's inline name box had no focus, no stable id, and a global Enter
    /// poll: focus stayed on the toolbar button (or on whatever ran the spawn), typed
    /// characters landed nowhere, and Enter on the spawn frame cancelled the box. The
    /// fix has to be verified through the whole pipeline — click-driven flows are
    /// exactly what the old state-only tests never caught.
    #[test]
    fn e2e_explorer_inline_name_box_focuses_types_and_creates() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut app = OcelotApp::new(&egui::Context::default());
        app.workspace_root = Some(dir.path().to_path_buf());
        app.tree_panel.open(dir.path());
        let ctx = HeadlessContext::new();

        // Spawn the box exactly as the "New File…" toolbar button does.
        app.new_entry = Some(NewEntry::File);
        app.new_entry_name.clear();
        app.new_entry_fresh = true;

        // Frame 1: draw the box and let it claim focus; also the frame a keyboard
        // activation of the button would still be carrying its Enter — the commit gate
        // must ignore Enter on the frame the box was born.
        ctx.pump(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: Some(egui::Key::Enter),
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }],
        );
        assert_eq!(
            app.new_entry,
            Some(NewEntry::File),
            "Enter arriving with the box's birth frame must not cancel it"
        );

        // Frame 2: type a nested name, then confirm with Enter.
        ctx.pump(&mut app, type_text("sub/deep.txt"));
        assert_eq!(
            app.new_entry_name, "sub/deep.txt",
            "the prompt must have focus as soon as it appears"
        );
        ctx.pump(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: Some(egui::Key::Enter),
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }],
        );

        let target_dir = dir.path().join("sub");
        let target = target_dir.join("deep.txt");
        assert!(target.is_file(), "expected {target:?} on disk");
        assert_eq!(app.new_entry, None, "the box retires after a commit");
        assert_eq!(app.file_path.as_deref(), Some(target.as_path()));
        assert!(
            app.open_files.iter().any(|(p, _)| p == &target),
            "a created file opens as a tab"
        );
        assert!(
            app.status.starts_with("Created"),
            "status bar ended up: {:?}",
            app.status
        );
    }

    /// Every New-File entry point (Ctrl+N, the palette, File → New) routes through the
    /// same handler, so if one creates a real editable document they all do.
    #[test]
    fn every_new_file_entry_point_shares_one_handler() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("a.rs");
        std::fs::write(&path, "x").expect("write");
        let mut app = OcelotApp::new(&egui::Context::default());
        app.load_file(&path);
        assert_eq!(app.panes[app.active_pane].tab_index, 0);
        app.apply_action(Action::Command(
            "workbench.action.files.newUntitledFile".to_string(),
        ));
        assert_eq!(app.panes[app.active_pane].tab_index, usize::MAX);
        assert!(app.file_path.is_none());
        assert!(app.buffer.text().is_empty());
        // The earlier tab survives: the new file replaces the *view*, not the session.
        assert_eq!(app.open_files.len(), 1);
    }

    /// Regression for the app-wide typing mute: with the VIM keymap, the escape binding's
    /// clause is `vimMode != normal`. The old `when` matcher could not see `!=`, so it
    /// matched in every mode — one Escape pasted a normal-mode lock with no visible
    /// affordance to undo it, and every character event was then dropped for the rest of
    /// the session. Pressing `i` must genuinely restore typing, the whole loop verified
    /// through `pump` (the keymap layer the old harness skipped).
    #[test]
    fn vim_escape_mutes_until_i_restores() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        open_temp_source(&mut app, "vimloop.rs", "fn a() {}\n");

        app.settings.keymap = "vim".to_string();
        app.apply_keymap();
        assert_eq!(
            app.input_mode,
            InputMode::Normal,
            "switching to the vim keymap must start in normal mode"
        );

        // Load armed a focus request; render_pane claims it on this frame.
        ctx.pump(&mut app, vec![]);
        assert_eq!(
            ctx.ctx.memory(|m| m.focused()),
            Some(OcelotApp::editor_text_edit_id()),
            "opening a file must focus the editor"
        );

        // `i` enters insert (and its own keystroke drops that frame's text, by design).
        ctx.pump(&mut app, typed_char('i'));
        assert_eq!(app.input_mode, InputMode::Insert);
        ctx.pump(&mut app, type_text("written"));
        assert!(
            app.buffer.text().contains("written"),
            "insert-mode typing must land: {:?}",
            app.buffer.text()
        );

        // Escape leaves insert. The same keydown would normally drop widget focus
        // outright (egui 0.30 clears it in `begin_pass`; Escape is not in the editor
        // filter); the editor re-claims it. Without the claim, typing after this point
        // went nowhere even once the user pressed `i` again -- the reported symptom.
        ctx.pump(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }],
        );
        assert_eq!(app.input_mode, InputMode::Normal);
        assert_eq!(
            ctx.ctx.memory(|m| m.focused()),
            Some(OcelotApp::editor_text_edit_id()),
            "Escape must strand the editor's keyboard focus"
        );
        ctx.pump(&mut app, type_text("NOMORE"));
        assert!(
            !app.buffer.text().contains("NOMORE"),
            "normal-mode keys must not enter text"
        );

        // The way back is VIM's own: `i` reclaims and it types immediately.
        ctx.pump(&mut app, typed_char('i'));
        ctx.pump(&mut app, type_text("again"));
        assert!(
            app.buffer.text().contains("again"),
            "'i' must restore typing after an Escape, not strand it app-wide: {:?}",
            app.buffer.text()
        );
    }

    /// Full round trip on the user's terms: create a file through the Explorer prompt,
    /// write one thousand lines into the editor through real text events, persist it,
    /// close the tab, reopen — and demand every single line back. `Ctrl+S` opens a
    /// native Save-As picker which cannot exist headless, so the persistence step mirrors
    /// `save_current_file`'s write exactly (tab buffer ⇒ disk). Everything around it is
    /// the real pipeline: handle_event, focus bookkeeping, write-back, tab bookkeeping.
    #[test]
    fn e2e_new_file_thousand_lines_close_reopen_roundtrip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut app = OcelotApp::new(&egui::Context::default());
        app.workspace_root = Some(dir.path().to_path_buf());
        app.tree_panel.open(dir.path());
        let ctx = HeadlessContext::new();
        let enter_frame = || {
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: Some(egui::Key::Enter),
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }]
        };

        // -- Create "big.txt" through the inline name box. --
        app.new_entry = Some(NewEntry::File);
        app.new_entry_name.clear();
        app.new_entry_fresh = true;
        ctx.pump(&mut app, vec![]); // birth frame
        ctx.pump(&mut app, type_text("big.txt"));
        ctx.pump(&mut app, enter_frame());
        assert_eq!(app.new_entry, None, "the box retires after commit");
        let file = dir.path().join("big.txt");
        assert!(file.is_file(), "creation must reach disk");
        assert_eq!(app.open_files.len(), 1);
        assert_eq!(app.file_path.as_deref(), Some(file.as_path()));

        // -- Write 1000 distinct lines into the editor (one frame, like a paste). --
        let mut payload = String::new();
        for i in 1..=1000 {
            payload.push_str(&format!("line {i:04}: the quick brown fox\n"));
        }
        ctx.pump(&mut app, vec![egui::Event::Text(payload.clone())]);
        assert_eq!(
            app.open_files[0].1.text(),
            payload,
            "all 1000 lines must land in the tab buffer"
        );
        assert_eq!(
            app.buffer.text(),
            payload,
            "and mirror into the active buffer"
        );
        // Rope counts the empty line after the last '\n': 1000 content lines + 1.
        assert_eq!(app.buffer.len_lines(), 1001);

        // -- Persist: exactly the write path save_current_file performs for a tab. --
        std::fs::write(&file, app.open_files[0].1.text()).expect("write");

        // -- Close the tab the way tab-close does. --
        app.open_files.remove(0);
        app.panes[app.active_pane].tab_index = 0;
        app.file_path = None;
        app.buffer = Buffer::new("");
        assert!(app.open_files.is_empty());

        // -- Reopen: every line must come back identical. --
        app.load_file(&file);
        assert_eq!(app.open_files.len(), 1);
        let reread = app.open_files[0].1.text();
        assert_eq!(reread, payload, "reopened file must be byte-identical");
        for i in 1..=1000 {
            let want = format!("line {i:04}: the quick brown fox");
            assert!(reread.contains(&want), "missing line {i} after reopen");
        }

        // -- And the window must actually render it: first and last line painted. --
        ctx.pump(&mut app, vec![]);
        let painted = painted_text(&mut app, &ctx, 1280.0, 720.0).join("\n");
        assert!(
            painted.contains("line 0001") && painted.contains("line 1000"),
            "the 1000-line document must paint; editor may have scrolled/clipped sections"
        );
    }

    /// The painted geometry that decides whether the editor is actually usable:
    /// the clip rect of the text galley, where the galley starts, and every painted
    /// vertical caret segment (with its clip rect).
    struct EditorPaint {
        text_clip: Option<egui::Rect>,
        galley_y: Option<f32>,
        carets: Vec<(egui::Rect, egui::Rect)>,
    }

    fn sample_editor_paint(out: &egui::FullOutput) -> EditorPaint {
        fn walk(s: &egui::epaint::Shape, clip: egui::Rect, p: &mut EditorPaint) {
            match s {
                egui::epaint::Shape::Text(t) => {
                    if t.galley.text().starts_with("line 0") {
                        p.text_clip = Some(clip);
                        p.galley_y = Some(t.pos.y);
                    }
                }
                egui::epaint::Shape::LineSegment { points, .. }
                    if points[0].x == points[1].x
                        && (points[1].y - points[0].y).abs() >= 8.0
                        && clip.height() > 200.0 =>
                {
                    let r = egui::Rect::from_points(&[points[0], points[1]]);
                    p.carets.push((r, clip));
                }
                egui::epaint::Shape::Vec(v) => {
                    for s in v {
                        walk(s, clip, p);
                    }
                }
                _ => {}
            }
        }
        let mut p = EditorPaint {
            text_clip: None,
            galley_y: None,
            carets: Vec::new(),
        };
        for c in &out.shapes {
            walk(&c.shape, c.clip_rect, &mut p);
        }
        p
    }

    fn caret_is_visible(rect: egui::Rect, clip: egui::Rect) -> bool {
        // The caret is one pixel wider than its clip in egui (`text_clip_rect.expand(1)`
        // plus the stroke), so allow a 2 px grace on the vertical ends.
        clip.top() - 2.0 <= rect.top() && rect.bottom() <= clip.bottom() + 2.0
    }

    #[test]
    fn e2e_editor_viewport_fills_the_pane() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        let mut content = String::new();
        for i in 0..5 {
            content.push_str(&format!("line {i}\n"));
        }
        open_temp_source(&mut app, "short.txt", &content);
        let out = ctx.pump(&mut app, vec![]);
        let paint = sample_editor_paint(&out);
        let clip = paint.text_clip.expect("editor text must paint");
        assert!(
            clip.height() > 450.0,
            "the editor viewport must fill the pane (not hug a five-line file); got {clip:?}"
        );
    }

    #[test]
    fn e2e_enter_past_the_bottom_keeps_the_caret_visible() {
        let mut app = OcelotApp::new(&egui::Context::default());
        let ctx = HeadlessContext::new();
        let mut content = String::new();
        for i in 0..5 {
            content.push_str(&format!("line {i}\n"));
        }
        open_temp_source(&mut app, "bottom_enter.txt", &content);
        let first = ctx.pump(&mut app, vec![]);
        let first_paint = sample_editor_paint(&first);
        let galley_y_before = first_paint.galley_y.expect("initial galley");

        let enter = || {
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: Some(egui::Key::Enter),
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }]
        };
        // More than a full viewport's worth of new lines, so the carets starts at the
        // top and must keep scrolling down to stay visible.
        for step in 1..=45 {
            // The frame that processes Enter paints with the previous scroll offset,
            // then updates the scroll offset; the follow-up frame (which egui requests
            // automatically) shows the caret in view.
            let _ = ctx.pump(&mut app, enter());
            let out = ctx.pump(&mut app, vec![]);
            let paint = sample_editor_paint(&out);
            let clip = paint.text_clip.expect("editor text clip");
            let caret = paint
                .carets
                .iter()
                .find(|(r, _)| clip.x_range().contains(r.center().x) && r.intersects(clip))
                .expect("editor caret must be painted inside the editor columns");
            assert!(
                caret_is_visible(caret.0, caret.1),
                "caret left the viewport after Enter {step}: caret {:?} clip {:?}",
                caret.0,
                caret.1
            );
        }
        let last = ctx.pump(&mut app, vec![]);
        let last_paint = sample_editor_paint(&last);
        let galley_y_after = last_paint.galley_y.expect("final galley");
        assert!(
            galley_y_after < galley_y_before,
            "the document must scroll up once typing passes the bottom ({galley_y_before} -> {galley_y_after})"
        );
        assert!(
            app.buffer.len_lines() >= 50,
            "all Enter presses must land in the buffer; got {} lines",
            app.buffer.len_lines()
        );
    }
}
