: Action::SetMode(InputMode::Normal),
                },
                // Basic normal-mode motions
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
            ],
        }
    }
}

/// An active keymap registry that resolves chords against the current input mode.
#[derive(Clone, Debug, Default)]
pub struct Keymap {
    bindings: Vec<KeyBinding>,
    /// Currently accumulated keys waiting for a chord to complete.
    pending: Vec<KeyChord>,
}

impl Keymap {
    /// Create an empty keymap.
    pub fn new() -> Self {
        Self::default()
    }

    /// Load a keybinding set into the active map.
    pub fn load(&mut self, bindings: Vec<KeyBinding>) {
        self.bindings = bindings;
        self.pending.clear();
    }

    /// Register one additional binding.
    pub fn add(&mut self, binding: KeyBinding) {
        self.bindings.push(binding);
    }

    /// Feed a key event and return the resolved action, if any.
    ///
    /// If the keystroke matches a prefix of one or more chords, it is buffered
    /// and `None` is returned until a full match or a timeout/invalidation.
    pub fn handle_key(&mut self, chord: KeyChord, mode: InputMode) -> Option<&Action> {
        self.pending.push(chord);

        let matches: Vec<&KeyBinding> = self
            .bindings
            .iter()
            .filter(|b| self.matches(b, mode))
            .collect();

        if matches.is_empty() {
            // No possible completion; reset pending.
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
            match mode {
                InputMode::Normal => {
                    if when.contains("vimMode == insert") || when.contains("vimMode == visual") {
                        return false;
                    }
                }
                InputMode::Insert => {
                    if when.contains("vimMode == normal") || when.contains("vimMode == visual") {
                        return false;
                    }
                }
                InputMode::Visual => {
                    if when.contains("vimMode == insert") || when.contains("vimMode == normal") {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Clear any pending chord state (e.g. on focus loss).
    pub fn reset(&mut self) {
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vscode_keymap_matches_simple_binding() {
        let mut km = Keymap::new();
        km.load(VscodeKeymap::new().bindings);
        let action = km.handle_key(KeyChord::with_modifier(KeyCode::Ctrl, 'o'), InputMode::Insert);
        assert_eq!(
            action,
            Some(&Action::Command("workbench.action.files.openFile".to_string()))
        );
    }

    #[test]
    fn vim_keymap_respects_mode() {
        let mut km = Keymap::new();
        km.load(VimKeymap::new().bindings);
        // 'i' in normal mode enters insert.
        let action = km.handle_key(KeyChord::plain('i'), InputMode::Normal);
        assert_eq!(action, Some(&Action::SetMode(InputMode::Insert)));
        // 'i' in insert mode should not match a normal-mode binding.
        km.reset();
        let action = km.handle_key(KeyChord::plain('i'), InputMode::Insert);
        assert!(action.is_none());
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
            Some(&Action::Command("workbench.action.showCommands".to_string()))
        );
    }
}
