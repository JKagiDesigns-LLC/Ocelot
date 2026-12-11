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
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            line_numbers: true,
            word_wrap: false,
            tab_size: 4,
            theme: "dark".to_string(),
            keymap: "vscode".to_string(),
            keybindings: Vec::new(),
            ai_provider: "ollama".to_string(),
            ai_endpoint: "http://localhost:11434".to_string(),
            ai_api_key: None,
            ai_model: "llama3.2".to_string(),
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
        }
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
    fn missing_file_returns_defaults() {
        let path = Path::new("/nonexistent/ocelot/settings.toml");
        let settings = EditorSettings::from_file(path).unwrap();
        assert_eq!(settings.theme, "dark");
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
