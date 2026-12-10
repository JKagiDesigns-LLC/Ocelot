//! Theme engine for Ocelot.
//!
//! Themes are stored as a flat map of token/workbench keys to 24-bit sRGB hex
//! colors. Built-in themes are defined by constructing a [`ThemeColors`] from
//! a static literal via [`ThemeColors::from_static`].

use std::collections::HashMap;

/// A parsed 24-bit sRGB color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    /// Parse a hex string like `#RRGGBB`.
    pub fn from_hex(hex: &str) -> Result<Self, String> {
        let hex = hex.trim();
        if !hex.starts_with('#') || hex.len() != 7 {
            return Err(format!("invalid hex color: {hex}"));
        }
        let parse = |s: &str| u8::from_str_radix(s, 16).map_err(|e| format!("{e}"));
        Ok(Self {
            r: parse(&hex[1..3])?,
            g: parse(&hex[3..5])?,
            b: parse(&hex[5..7])?,
        })
    }

    /// Return the hex representation without the leading `#`.
    pub fn to_hex(&self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// A set of named colors keyed by scope/workbench identifier.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeColors {
    colors: HashMap<String, Color>,
}

impl ThemeColors {
    /// Build a theme from a static list of `(key, hex)` pairs.
    ///
    /// This is not a `const fn` because `HashMap` initialization is not
    /// const, but it is called once at startup for each built-in theme.
    pub fn from_static(entries: &[(&'static str, &'static str)]) -> Self {
        let mut colors = HashMap::with_capacity(entries.len());
        for (k, hex) in entries {
            colors.insert(k.to_string(), Color::from_hex(hex).unwrap());
        }
        Self { colors }
    }

    pub fn get(&self, key: &str) -> Option<Color> {
        self.colors.get(key).copied()
    }

    pub fn set(&mut self, key: impl Into<String>, color: Color) {
        self.colors.insert(key.into(), color);
    }

    pub fn validate(&self) -> Result<(), String> {
        for (k, v) in &self.colors {
            if v.to_hex().len() != 6 {
                return Err(format!("invalid color stored for {k}"));
            }
        }
        Ok(())
    }
}

macro_rules! theme_from_static {
    ($($key:literal : $hex:literal),* $(,)?) => {{
        const ENTRIES: &[(&str, &str)] = &[$(( $key, $hex )),*];
        ThemeColors::from_static(ENTRIES)
    }};
}

pub static DARK: std::sync::LazyLock<ThemeColors> = std::sync::LazyLock::new(|| {
    theme_from_static! {
        "editor.background": "#1E1E1E",
        "editor.foreground": "#D4D4D4",
        "editorLineNumber.foreground": "#858585",
        "editorLineNumber.activeForeground": "#C6C6C6",
        "editor.selectionBackground": "#264F78",
        "editorCursor.foreground": "#D4D4D4",
        "editorWhitespace.foreground": "#3E3E3E",
        "editorIndentGuide.background": "#404040",
        "editorIndentGuide.activeBackground": "#707070",
        "statusBar.background": "#007ACC",
        "statusBar.foreground": "#FFFFFF",
        "activityBar.background": "#333333",
        "activityBar.foreground": "#FFFFFF",
        "sideBar.background": "#252526",
        "sideBar.foreground": "#CCCCCC",
        "titleBar.activeBackground": "#3C3C3C",
        "titleBar.activeForeground": "#CCCCCC",
        "text": "#D4D4D4",
        "string": "#CE9178",
        "string.regexp": "#D16969",
        "comment": "#6A9955",
        "keyword": "#569CD6",
        "keyword.control": "#C586C0",
        "storage.type": "#569CD6",
        "storage.modifier": "#569CD6",
        "entity.name.type": "#4EC9B0",
        "entity.name.function": "#DCDCAA",
        "entity.name.namespace": "#4EC9B0",
        "variable": "#9CDCFE",
        "variable.parameter": "#9CDCFE",
        "constant": "#4FC1FF",
        "constant.numeric": "#B5CEA8",
        "support.type": "#4EC9B0",
        "support.function": "#DCDCAA",
        "invalid": "#F44747",
    }
});

pub static LIGHT: std::sync::LazyLock<ThemeColors> = std::sync::LazyLock::new(|| {
    theme_from_static! {
        "editor.background": "#FFFFFF",
        "editor.foreground": "#000000",
        "editorLineNumber.foreground": "#237893",
        "editorLineNumber.activeForeground": "#0B216F",
        "editor.selectionBackground": "#ADD6FF",
        "editorCursor.foreground": "#000000",
        "editorWhitespace.foreground": "#BFBFBF",
        "editorIndentGuide.background": "#D3D3D3",
        "editorIndentGuide.activeBackground": "#939393",
        "statusBar.background": "#007ACC",
        "statusBar.foreground": "#FFFFFF",
        "activityBar.background": "#2C2C2C",
        "activityBar.foreground": "#FFFFFF",
        "sideBar.background": "#F3F3F3",
        "sideBar.foreground": "#616161",
        "titleBar.activeBackground": "#DDDDDD",
        "titleBar.activeForeground": "#333333",
        "text": "#000000",
        "string": "#A31515",
        "string.regexp": "#811F3F",
        "comment": "#008000",
        "keyword": "#0000FF",
        "keyword.control": "#AF00DB",
        "storage.type": "#0000FF",
        "storage.modifier": "#0000FF",
        "entity.name.type": "#267F99",
        "entity.name.function": "#795E26",
        "entity.name.namespace": "#267F99",
        "variable": "#001080",
        "variable.parameter": "#001080",
        "constant": "#0070C1",
        "constant.numeric": "#098658",
        "support.type": "#267F99",
        "support.function": "#795E26",
        "invalid": "#FF0000",
    }
});

pub static HIGH_CONTRAST: std::sync::LazyLock<ThemeColors> = std::sync::LazyLock::new(|| {
    theme_from_static! {
        "editor.background": "#000000",
        "editor.foreground": "#FFFFFF",
        "editorLineNumber.foreground": "#FFFFFF",
        "editorLineNumber.activeForeground": "#FFFFFF",
        "editor.selectionBackground": "#FFFFFF",
        "editor.selectionForeground": "#000000",
        "editorCursor.foreground": "#FFFFFF",
        "editorWhitespace.foreground": "#FFFFFF",
        "editorIndentGuide.background": "#FFFFFF",
        "editorIndentGuide.activeBackground": "#FFFFFF",
        "statusBar.background": "#000000",
        "statusBar.foreground": "#FFFFFF",
        "activityBar.background": "#000000",
        "activityBar.foreground": "#FFFFFF",
        "sideBar.background": "#000000",
        "sideBar.foreground": "#FFFFFF",
        "titleBar.activeBackground": "#000000",
        "titleBar.activeForeground": "#FFFFFF",
        "text": "#FFFFFF",
        "string": "#FFFF00",
        "string.regexp": "#FF00FF",
        "comment": "#FFFFFF",
        "keyword": "#FFFFFF",
        "keyword.control": "#FFFFFF",
        "storage.type": "#FFFFFF",
        "storage.modifier": "#FFFFFF",
        "entity.name.type": "#FFFFFF",
        "entity.name.function": "#FFFFFF",
        "entity.name.namespace": "#FFFFFF",
        "variable": "#FFFFFF",
        "variable.parameter": "#FFFFFF",
        "constant": "#FFFFFF",
        "constant.numeric": "#FFFFFF",
        "support.type": "#FFFFFF",
        "support.function": "#FFFFFF",
        "invalid": "#FFFFFF",
    }
});

#[derive(Clone, Debug, Default)]
pub struct ThemeRegistry {
    themes: HashMap<String, ThemeColors>,
}

impl ThemeRegistry {
    pub fn with_builtins() -> Self {
        let mut themes = HashMap::new();
        themes.insert("dark".to_string(), DARK.clone());
        themes.insert("light".to_string(), LIGHT.clone());
        themes.insert("high-contrast".to_string(), HIGH_CONTRAST.clone());
        Self { themes }
    }

    pub fn get(&self, id: &str) -> Option<&ThemeColors> {
        self.themes.get(id)
    }

    pub fn register(&mut self, id: impl Into<String>, theme: ThemeColors) {
        self.themes.insert(id.into(), theme);
    }

    pub fn ids(&self) -> Vec<&String> {
        self.themes.keys().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_themes_are_valid() {
        assert!(DARK.validate().is_ok());
        assert!(LIGHT.validate().is_ok());
        assert!(HIGH_CONTRAST.validate().is_ok());
    }

    #[test]
    fn dark_has_editor_colors() {
        let bg = DARK.get("editor.background").unwrap();
        assert_eq!(bg.to_hex(), "1E1E1E");
    }

    #[test]
    fn registry_contains_builtins() {
        let reg = ThemeRegistry::with_builtins();
        assert!(reg.get("dark").is_some());
        assert!(reg.get("light").is_some());
    }
}
