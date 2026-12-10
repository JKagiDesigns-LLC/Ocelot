//! Core editor engine: text buffer, coordinates, keybindings, themes, and settings.

pub mod buffer;
pub mod keymap;
pub mod settings;
pub mod theme;

pub use buffer::{Buffer, Position, Range, TextEdit};
pub use keymap::{
    Action, InputMode, KeyBinding, KeyChord, KeyCode, Keymap, VimKeymap, VscodeKeymap,
};
pub use settings::{EditorSettings, KeyBindingOverride, SettingsError};
pub use theme::{ThemeColors, ThemeRegistry};
