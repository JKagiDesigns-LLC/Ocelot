: "#CE9178",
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

/// Light default theme.
pub const LIGHT: ThemeColors = theme_from_static! {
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

/// High contrast dark theme.
pub const HIGH_CONTRAST: ThemeColors = theme_from_static! {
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
}
