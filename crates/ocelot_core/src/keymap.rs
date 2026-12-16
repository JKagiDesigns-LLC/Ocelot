//! Keybinding engine supporting VSCode-style keymaps and VIM modal editing.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeyCode {
    Char(char),
    Ctrl,
    Shift,
    Alt,
    Escape,
    Enter,
    Tab,
    Backspace,
    Delete,
    F(u8),
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    pub modifiers: Vec<KeyCode>,
    pub key: KeyCode,
}

impl KeyChord {
    pub fn plain(c: char) -> Self {
        Self {
            modifiers: Vec::new(),
            key: KeyCode::Char(c),
        }
    }

    pub fn with_modifier(modifier: KeyCode, c: char) -> Self {
        Self {
            modifiers: vec![modifier],
            key: KeyCode::Char(c),
        }
    }

    pub fn two_modifiers(m1: KeyCode, m2: KeyCode, c: char) -> Self {
        Self {
            modifiers: vec![m1, m2],
            key: KeyCode::Char(c),
        }
    }

    pub fn key(key: KeyCode) -> Self {
        Self {
            modifiers: Vec::new(),
            key,
        }
    }
}

impl std::fmt::Display for KeyChord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for m in &self.modifiers {
            write!(f, "{}+", m)?;
        }
        write!(f, "{}", self.key)
    }
}

impl std::fmt::Display for KeyCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyCode::Char(c) => write!(f, "{}", c),
            KeyCode::Ctrl => write!(f, "ctrl"),
            KeyCode::Shift => write!(f, "shift"),
            KeyCode::Alt => write!(f, "alt"),
            KeyCode::Escape => write!(f, "esc"),
            KeyCode::Enter => write!(f, "enter"),
            KeyCode::Tab => write!(f, "tab"),
            KeyCode::Backspace => write!(f, "backspace"),
            KeyCode::Delete => write!(f, "delete"),
            KeyCode::F(n) => write!(f, "f{}", n),
            KeyCode::Left => write!(f, "left"),
            KeyCode::Right => write!(f, "right"),
            KeyCode::Up => write!(f, "up"),
            KeyCode::Down => write!(f, "down"),
            KeyCode::Home => write!(f, "home"),
            KeyCode::End => write!(f, "end"),
            KeyCode::PageUp => write!(f, "pageup"),
            KeyCode::PageDown => write!(f, "pagedown"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Normal,
    Insert,
    Visual,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Command(String),
    SetMode(InputMode),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyBinding {
    pub keys: Vec<KeyChord>,
    pub when: Option<String>,
    pub context: Option<String>,
    pub action: Action,
}

#[derive(Clone, Debug, Default)]
pub struct VscodeKeymap {
    pub bindings: Vec<KeyBinding>,
}

impl VscodeKeymap {
    pub fn new() -> Self {
        Self {
            bindings: vec![
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'n')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.files.newUntitledFile".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'o')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.files.openFile".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 's')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.files.save".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'q')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.quit".to_string()),
                },
                // Ctrl+P opens the quick-open file finder, matching VS Code. Shift+Ctrl+P
                // stays the command palette. The two were collapsed into a single binding
                // here, which left `workbench.action.quickOpen` -- and so the whole
                // file-finder UI -- unreachable from the keyboard.
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'p')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.quickOpen".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'p')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.showCommands".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::key(KeyCode::F(1))],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.showCommands".to_string()),
                },
                // Folding, on VS Code's chords.
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, '[')],
                    when: None,
                    context: None,
                    action: Action::Command("editor.fold".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, ']')],
                    when: None,
                    context: None,
                    action: Action::Command("editor.unfold".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'k')],
                    when: None,
                    context: None,
                    action: Action::Command("editor.foldAll".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'j')],
                    when: None,
                    context: None,
                    action: Action::Command("editor.unfoldAll".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, '=')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.zoomIn".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, '-')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.zoomOut".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'f')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.find".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'h')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.replaceInFiles".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'f')],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.globalSearch".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'z')],
                    when: None,
                    context: None,
                    action: Action::Command("undo".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'y')],
                    when: None,
                    context: None,
                    action: Action::Command("redo".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord {
                        modifiers: Vec::new(),
                        key: KeyCode::F(5),
                    }],
                    when: None,
                    context: None,
                    action: Action::Command("workbench.action.debug.start".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'b')],
                    when: None,
                    context: None,
                    action: Action::Command("ocelot.action.toggleBlameGutter".to_string()),
                },
            ],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VimKeymap {
    pub bindings: Vec<KeyBinding>,
}

impl VimKeymap {
    pub fn new() -> Self {
        Self {
            bindings: vec![
                KeyBinding {
                    keys: vec![KeyChord::plain('i')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::SetMode(InputMode::Insert),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('a')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::SetMode(InputMode::Insert),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('v')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::SetMode(InputMode::Visual),
                },
                KeyBinding {
                    keys: vec![KeyChord::key(KeyCode::Escape)],
                    when: Some("vimMode != normal".to_string()),
                    context: None,
                    action: Action::SetMode(InputMode::Normal),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('h')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.motion.left".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('j')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.motion.down".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('k')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.motion.up".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('l')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.motion.right".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('x')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.delete.char".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('u')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.undo".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::with_modifier(KeyCode::Ctrl, 'r')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.redo".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain(':')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.commandLine".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('q')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.macro.start".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('Q')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.macro.stop".to_string()),
                },
                KeyBinding {
                    keys: vec![KeyChord::plain('@')],
                    when: Some("vimMode == normal".to_string()),
                    context: None,
                    action: Action::Command("vim.macro.play".to_string()),
                },
            ],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Keymap {
    bindings: Vec<KeyBinding>,
    pending: Vec<KeyChord>,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(&mut self, bindings: Vec<KeyBinding>) {
        self.bindings = bindings;
        self.pending.clear();
    }

    pub fn add(&mut self, binding: KeyBinding) {
        self.bindings.push(binding);
    }

    /// Iterate over all bindings in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = &KeyBinding> {
        self.bindings.iter()
    }

    pub fn handle_key(&mut self, chord: KeyChord, mode: InputMode) -> Option<&Action> {
        self.pending.push(chord);
        let matches: Vec<&KeyBinding> = self
            .bindings
            .iter()
            .filter(|b| self.matches(b, mode))
            .collect();
        if matches.is_empty() {
            self.pending.clear();
            return None;
        }
        let exact = matches.iter().find(|b| b.keys.len() == self.pending.len());
        if exact.is_some() {
            self.pending.clear();
        }
        exact.map(|b| &b.action)
    }

    fn matches(&self, binding: &KeyBinding, mode: InputMode) -> bool {
        if binding.keys.len() < self.pending.len() {
            return false;
        }
        for (a, b) in self.pending.iter().zip(binding.keys.iter()) {
            if a != b {
                return false;
            }
        }
        if let Some(ref when) = binding.when {
            if !mode_satisfies(when, mode) {
                return false;
            }
        }
        true
    }

    pub fn reset(&mut self) {
        self.pending.clear();
    }
}

/// Evaluate a `when` clause against the current input mode.
///
/// The shipped grammar is exactly two shapes, both keyed on `vimMode`:
/// `vimMode == normal` and `vimMode != normal` (the escape binding). Anything
/// unrecognized imposes no constraint, matching how the previous
/// `contains`-based check behaved for text it did not know.
///
/// The `!=` shape is what the old string matching could not see: it contains no
/// `== X` token for any mode, so it matched in every mode. The VIM keymap's
/// escape-to-normal binding fired inside Insert mode as well, and since any key
/// outside Insert suppresses text events app-wide, one Escape with the VIM
/// keymap selected muted every text field — editor, inline rename, palette —
/// until restart. That is the "cannot type anywhere" report.
fn mode_satisfies(when: &str, mode: InputMode) -> bool {
    let name = match mode {
        InputMode::Normal => "normal",
        InputMode::Insert => "insert",
        InputMode::Visual => "visual",
    };
    let clause = when.trim();
    if let Some(rest) = clause.strip_prefix("vimMode ==") {
        return rest.trim() == name;
    }
    if let Some(rest) = clause.strip_prefix("vimMode !=") {
        return rest.trim() != name;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vscode_keymap_matches_simple_binding() {
        let mut km = Keymap::new();
        km.load(VscodeKeymap::new().bindings);
        let action = km.handle_key(
            KeyChord::with_modifier(KeyCode::Ctrl, 'o'),
            InputMode::Insert,
        );
        assert_eq!(
            action,
            Some(&Action::Command(
                "workbench.action.files.openFile".to_string()
            ))
        );
    }

    fn vscode() -> Keymap {
        let mut km = Keymap::new();
        km.load(VscodeKeymap::new().bindings);
        km
    }

    fn action_of(km: &mut Keymap, chord: KeyChord) -> Option<String> {
        match km.handle_key(chord, InputMode::Insert) {
            Some(Action::Command(name)) => Some(name.clone()),
            _ => None,
        }
    }

    #[test]
    fn ctrl_p_opens_the_quick_open_file_finder() {
        // Ctrl+P must reach the file finder, not the command palette: the two were
        // collapsed into one binding, which left the finder's UI unreachable.
        let mut km = vscode();
        assert_eq!(
            action_of(&mut km, KeyChord::with_modifier(KeyCode::Ctrl, 'p')).as_deref(),
            Some("workbench.action.quickOpen")
        );
    }

    #[test]
    fn shift_ctrl_p_still_opens_the_command_palette() {
        let mut km = vscode();
        let chord = KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'p');
        assert_eq!(
            action_of(&mut km, chord).as_deref(),
            Some("workbench.action.showCommands")
        );
    }

    #[test]
    fn binding_ctrl_p_left_the_other_ctrl_shortcuts_alone() {
        // An early `return` on any Ctrl chord would swallow these; assert the siblings of
        // Ctrl+P still resolve, so a future edit cannot reintroduce that regression.
        for (chord, expected) in [
            (
                KeyChord::with_modifier(KeyCode::Ctrl, 's'),
                "workbench.action.files.save",
            ),
            (
                KeyChord::with_modifier(KeyCode::Ctrl, 'o'),
                "workbench.action.files.openFile",
            ),
            (
                KeyChord::with_modifier(KeyCode::Ctrl, 'n'),
                "workbench.action.files.newUntitledFile",
            ),
        ] {
            let mut km = vscode();
            assert_eq!(
                action_of(&mut km, chord).as_deref(),
                Some(expected),
                "Ctrl chord {expected} must not be shadowed"
            );
        }
    }

    #[test]
    fn vim_keymap_respects_mode() {
        let mut km = Keymap::new();
        km.load(VimKeymap::new().bindings);
        let action = km.handle_key(KeyChord::plain('i'), InputMode::Normal);
        assert_eq!(action, Some(&Action::SetMode(InputMode::Insert)));
        km.reset();
        let action = km.handle_key(KeyChord::plain('i'), InputMode::Insert);
        assert!(action.is_none());
    }

    /// The escape binding's clause is `vimMode != normal`. The old `contains("== X")`
    /// matcher understood only equality, so this binding matched in EVERY mode: one
    /// Escape while in Insert mode flipped the app to Normal, and from then on every
    /// keypress suppressed the frame's text events — typing died app-wide.
    #[test]
    fn escape_only_leaves_insert_and_stops_matching_inside_normal() {
        let mut km = Keymap::new();
        km.load(VimKeymap::new().bindings);
        let escape = KeyChord::key(KeyCode::Escape);
        let from_insert = km.handle_key(escape.clone(), InputMode::Insert);
        assert_eq!(from_insert, Some(&Action::SetMode(InputMode::Normal)));
        km.reset();
        let from_visual = km.handle_key(escape.clone(), InputMode::Visual);
        assert_eq!(from_visual, Some(&Action::SetMode(InputMode::Normal)));
        km.reset();
        let from_normal = km.handle_key(escape, InputMode::Normal);
        assert!(
            from_normal.is_none(),
            "already normal: != normal must not match"
        );
    }

    #[test]
    fn when_clauses_parse_both_comparisons() {
        assert!(mode_satisfies("vimMode == insert", InputMode::Insert));
        assert!(!mode_satisfies("vimMode == insert", InputMode::Normal));
        assert!(mode_satisfies("vimMode != normal", InputMode::Insert));
        assert!(mode_satisfies("vimMode != normal", InputMode::Visual));
        assert!(!mode_satisfies("vimMode != normal", InputMode::Normal));
        assert!(
            mode_satisfies("editorHasSelection", InputMode::Insert),
            "an unknown clause must not gate the binding"
        );
    }

    #[test]
    fn chord_prefix_is_buffered() {
        let mut km = Keymap::new();
        km.load(VscodeKeymap::new().bindings);
        let ctrl = KeyChord::with_modifier(KeyCode::Ctrl, ' ');
        let shift_p = KeyChord::two_modifiers(KeyCode::Ctrl, KeyCode::Shift, 'p');
        let first = km.handle_key(ctrl, InputMode::Insert);
        assert!(first.is_none());
        let second = km.handle_key(shift_p, InputMode::Insert);
        assert_eq!(
            second,
            Some(&Action::Command(
                "workbench.action.showCommands".to_string()
            ))
        );
    }
}
