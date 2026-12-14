//! Settings persistence: TOML files for workspace and user configuration.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyBindingOverride {
    pub key: String,
    pub command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

#[derive(Debug)]
pub enum SettingsError {
    Io(std::io::Error),
    Toml(toml::de::Error),
    TomlSer(toml::ser::Error),
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::Toml(e) => write!(f, "toml parse error: {e}"),
            Self::TomlSer(e) => write!(f, "toml serialize error: {e}"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl From<std::io::Error> for SettingsError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<toml::de::Error> for SettingsError {
    fn from(e: toml::de::Error) -> Self {
        Self::Toml(e)
    }
}

impl From<toml::ser::Error> for SettingsError {
    fn from(e: toml::ser::Error) -> Self {
        Self::TomlSer(e)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub font_size: f32,
    pub line_numbers: bool,
    pub word_wrap: bool,
    pub tab_size: usize,
    pub theme: String,
    pub keymap: String,
    /// Stable anonymous installer identity, generated on first run and persisted here.
    /// Extension-install telemetry attaches it as `user_id` so jkd-ops can count
    /// distinct installers per extension without ever storing a name or address.
    #[serde(default)]
    pub install_id: Option<String>,
    #[serde(default)]
    pub keybindings: Vec<KeyBindingOverride>,
    /// Active AI provider: "openai", "anthropic", or "ollama".
    pub ai_provider: String,
    /// Base URL / endpoint for the selected AI provider.
    pub ai_endpoint: String,
    /// API key for cloud providers. Stored in user settings only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_api_key: Option<String>,
    /// Model identifier for the selected provider.
    pub ai_model: String,
    /// Whether the editor sends anonymous usage and crash events.
    ///
    /// Defaults to `true`, which is what the website's "Telemetry is opt-out"
    /// promises -- but the promise only holds because this is now reachable from
    /// the settings panel and survives a restart. Before this field existed there
    /// was no way for a user to turn it off at all.
    pub telemetry_enabled: bool,
    /// Whether to check for updates on startup.
    pub check_for_updates: bool,
    /// Whether the integrated terminal panel is open.
    pub show_terminal: bool,
    /// Whether the SCM panel is shown.
    pub show_scm: bool,
    /// Whether to show the minimap.
    pub minimap: bool,
    /// Whether to highlight the active line.
    pub highlight_active_line: bool,
    /// Whether to auto-close brackets and quotes while typing.
    pub auto_close_brackets: bool,
    /// Whether to trim trailing whitespace on save.
    pub trim_trailing_whitespace: bool,
    /// Whether to insert a final newline on save.
    pub insert_final_newline: bool,
    /// Whether to show whitespace characters.
    pub render_whitespace: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            line_numbers: true,
            word_wrap: false,
            tab_size: 4,
            theme: "ocelot-night".to_string(),
            keymap: "vscode".to_string(),
            install_id: None,
            keybindings: Vec::new(),
            ai_provider: "ollama".to_string(),
            ai_endpoint: "http://localhost:11434".to_string(),
            ai_api_key: None,
            ai_model: "llama3.2".to_string(),
            telemetry_enabled: true,
            check_for_updates: true,
            show_terminal: false,
            show_scm: true,
            minimap: true,
            highlight_active_line: true,
            auto_close_brackets: true,
            trim_trailing_whitespace: false,
            insert_final_newline: true,
            render_whitespace: false,
        }
    }
}

impl EditorSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_file(path: &Path) -> Result<Self, SettingsError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        std::fs::write(path, text)?;
        Ok(())
    }

    pub fn user_dir() -> Option<std::path::PathBuf> {
        dirs::config_dir().map(|d| d.join("ocelot"))
    }

    pub fn user_file() -> Option<std::path::PathBuf> {
        Self::user_dir().map(|d| d.join("settings.toml"))
    }

    /// Load the merged effective settings: user < workspace < folder.
    pub fn load_effective(
        workspace_root: Option<&Path>,
        folder_root: Option<&Path>,
    ) -> Result<Self, SettingsError> {
        let mut effective = Self::default();
        if let Some(user) = Self::user_file().as_deref() {
            effective = effective.merge(&Self::from_file(user)?);
        }
        if let Some(ws) = workspace_root {
            effective = effective.merge(&Self::from_file(&ws.join(".ocelot/settings.toml"))?);
        }
        if let Some(folder) = folder_root {
            effective = effective.merge(&Self::from_file(&folder.join(".ocelot/settings.toml"))?);
        }
        Ok(effective)
    }

    /// Merge another layer over self: non-default values from `other` win.
    fn merge(self, other: &Self) -> Self {
        Self {
            font_size: if other.font_size != Self::default().font_size {
                other.font_size
            } else {
                self.font_size
            },
            line_numbers: if other.line_numbers != Self::default().line_numbers {
                other.line_numbers
            } else {
                self.line_numbers
            },
            word_wrap: if other.word_wrap != Self::default().word_wrap {
                other.word_wrap
            } else {
                self.word_wrap
            },
            tab_size: if other.tab_size != Self::default().tab_size {
                other.tab_size
            } else {
                self.tab_size
            },
            theme: if other.theme != Self::default().theme {
                other.theme.clone()
            } else {
                self.theme
            },
            keymap: if other.keymap != Self::default().keymap {
                other.keymap.clone()
            } else {
                self.keymap
            },
            install_id: if other.install_id.is_some() {
                other.install_id.clone()
            } else {
                self.install_id.clone()
            },
            keybindings: if other.keybindings.is_empty() {
                self.keybindings
            } else {
                other.keybindings.clone()
            },
            ai_provider: if other.ai_provider != Self::default().ai_provider {
                other.ai_provider.clone()
            } else {
                self.ai_provider
            },
            ai_endpoint: if other.ai_endpoint != Self::default().ai_endpoint {
                other.ai_endpoint.clone()
            } else {
                self.ai_endpoint
            },
            ai_api_key: other.ai_api_key.clone().or(self.ai_api_key),
            ai_model: if other.ai_model != Self::default().ai_model {
                other.ai_model.clone()
            } else {
                self.ai_model
            },
            telemetry_enabled: pick(
                self.telemetry_enabled,
                other.telemetry_enabled,
                Self::default().telemetry_enabled,
            ),
            check_for_updates: pick(
                self.check_for_updates,
                other.check_for_updates,
                Self::default().check_for_updates,
            ),
            show_terminal: pick(
                self.show_terminal,
                other.show_terminal,
                Self::default().show_terminal,
            ),
            show_scm: pick(self.show_scm, other.show_scm, Self::default().show_scm),
            minimap: pick(self.minimap, other.minimap, Self::default().minimap),
            highlight_active_line: pick(
                self.highlight_active_line,
                other.highlight_active_line,
                Self::default().highlight_active_line,
            ),
            auto_close_brackets: pick(
                self.auto_close_brackets,
                other.auto_close_brackets,
                Self::default().auto_close_brackets,
            ),
            trim_trailing_whitespace: pick(
                self.trim_trailing_whitespace,
                other.trim_trailing_whitespace,
                Self::default().trim_trailing_whitespace,
            ),
            insert_final_newline: pick(
                self.insert_final_newline,
                other.insert_final_newline,
                Self::default().insert_final_newline,
            ),
            render_whitespace: pick(
                self.render_whitespace,
                other.render_whitespace,
                Self::default().render_whitespace,
            ),
        }
    }
}

/// Merge one field: `other` wins unless it still equals the default, in which case
/// the value from the lower-precedence layer is kept.
///
/// A free function rather than a closure so every overriding layer in `merge`
/// reads the same way and the precedence rule exists in exactly one place.
fn pick<T: PartialEq + Copy>(base: T, other: T, default: T) -> T {
    if other != default {
        other
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_default_settings() {
        let settings = EditorSettings::new();
        let text = toml::to_string(&settings).unwrap();
        let parsed: EditorSettings = toml::from_str(&text).unwrap();
        assert_eq!(parsed.font_size, settings.font_size);
        assert_eq!(parsed.tab_size, settings.tab_size);
        assert_eq!(parsed.theme, settings.theme);
        assert_eq!(parsed.keymap, settings.keymap);
    }

    #[test]
    fn telemetry_is_on_by_default_and_survives_a_roundtrip() {
        // The website promises telemetry is opt-out, so the default has to be on
        // AND the user's choice has to persist. A default that could not be
        // turned off (the state before this field existed) is not opt-out.
        let settings = EditorSettings::new();
        assert!(settings.telemetry_enabled);

        let mut off = settings.clone();
        off.telemetry_enabled = false;
        let text = toml::to_string(&off).unwrap();
        let parsed: EditorSettings = toml::from_str(&text).unwrap();
        assert!(
            !parsed.telemetry_enabled,
            "an explicit opt-out must survive"
        );
    }

    #[test]
    fn a_saved_false_is_not_treated_as_absent() {
        // The dangerous failure mode: serialising `false` and reading it back must
        // not fall through to the `true` default, which would silently re-enable
        // telemetry for a user who had switched it off.
        let toml = "telemetry_enabled = false\ncheck_for_updates = false\n";
        let parsed: EditorSettings = toml::from_str(toml).unwrap();
        assert!(!parsed.telemetry_enabled);
        assert!(!parsed.check_for_updates);
    }

    #[test]
    fn merge_lets_a_non_default_override_win() {
        let base = EditorSettings::new();
        let mut layer = EditorSettings::new();
        layer.word_wrap = true; // non-default: must win
        let merged = base.merge(&layer);
        assert!(merged.word_wrap);
    }

    #[test]
    fn merge_keeps_the_base_when_the_layer_is_left_at_default() {
        // A project settings file that omits a key parses to the default, and must
        // not clobber a user-level choice.
        let mut base = EditorSettings::new();
        base.telemetry_enabled = false;
        let layer = EditorSettings::new();
        let merged = base.merge(&layer);
        assert!(
            !merged.telemetry_enabled,
            "a default-valued layer must not re-enable telemetry"
        );
    }

    #[test]
    fn every_new_toggle_defaults_to_something_sane() {
        let s = EditorSettings::new();
        assert!(s.auto_close_brackets);
        assert!(s.check_for_updates);
        assert!(s.highlight_active_line);
        assert!(s.insert_final_newline);
        assert!(s.minimap);
        assert!(s.show_scm);
        assert!(!s.render_whitespace);
        assert!(!s.show_terminal);
        assert!(!s.trim_trailing_whitespace);
    }

    #[test]
    fn missing_file_returns_defaults() {
        let path = Path::new("/nonexistent/ocelot/settings.toml");
        let settings = EditorSettings::from_file(path).unwrap();
        // The default is the darker workbench palette, not literal VS Code Dark+.
        assert_eq!(settings.theme, "ocelot-night");
        assert!(settings.line_numbers);
    }

    #[test]
    fn merge_prefers_non_default_values() {
        let base = EditorSettings::default();
        let layer = EditorSettings {
            theme: "light".to_string(),
            font_size: 18.0,
            ..Default::default()
        };
        let merged = base.merge(&layer);
        assert_eq!(merged.theme, "light");
        assert_eq!(merged.font_size, 18.0);
        assert!(merged.line_numbers);
    }
}
