//! Core editor engine: text buffer, coordinates, keybindings, themes, and settings.

pub mod brackets;
pub mod buffer;
pub mod cursor;
pub mod diff;
pub mod fold;
pub mod fuzzy;
pub mod keymap;
pub mod macros;
pub mod remote;
pub mod search;
pub mod settings;
pub mod snippets;
pub mod syntax;
pub mod tasks;
pub mod terminal;
pub mod theme;
pub mod workspace;

pub use buffer::{
    compile_search, match_index_at, next_match_index, prev_match_index, Buffer, Position, Range,
    SearchOptions, TextEdit,
};
pub use fold::{FoldState, FoldSummary, VisibleLine};
pub use keymap::{
    Action, InputMode, KeyBinding, KeyChord, KeyCode, Keymap, VimKeymap, VscodeKeymap,
};
pub use settings::{EditorSettings, KeyBindingOverride, SettingsError};
pub use syntax::{
    fold_regions_for_path, highlight_text_for_path, FoldRegion, HighlightKind, HighlightSpan,
    Highlighter,
};
pub use theme::{ThemeColors, ThemeRegistry};
pub use workspace::{WorkspaceEntry, WorkspaceError, WorkspaceTree};
