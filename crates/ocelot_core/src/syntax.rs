//! Tree-sitter based syntax highlighting.

use streaming_iterator::StreamingIterator;
use tree_sitter::{Parser, Query, QueryCursor};

/// A syntax highlight span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightKind {
    Comment,
    Keyword,
    String,
    Number,
    Function,
    Type,
    Variable,
    Operator,
    Punctuation,
    Other,
}

/// A half-open byte range and its highlight class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub kind: HighlightKind,
}

/// Detects the language from a file name and extension.
pub fn language_for_path(path: &std::path::Path) -> Option<&'static str> {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_lowercase();
        if lower == "makefile" || lower == "gnumakefile" {
            return None; // no bundled make grammar
        }
        if lower == "dockerfile" || lower.starts_with("dockerfile.") {
            return Some("bash");
        }
    }
    let ext = path.extension().and_then(|e| e.to_str())?;
    match ext {
        "rs" => Some("rust"),
        "js" | "mjs" | "cjs" | "jsx" => Some("javascript"),
        "ts" => Some("typescript"),
        "tsx" => Some("tsx"),
        "py" | "pyi" => Some("python"),
        "go" => Some("go"),
        "c" | "h" => Some("c"),
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => Some("cpp"),
        "json" => Some("json"),
        "sh" | "bash" | "zsh" => Some("bash"),
        "html" | "htm" => Some("html"),
        "css" => Some("css"),
        _ => None,
    }
}

/// A highlighter that parses source text and returns highlight spans.
pub struct Highlighter {
    language: tree_sitter::Language,
    highlight_query: Query,
}

impl Highlighter {
    /// Create a highlighter for a supported language, or `None` if unsupported.
    pub fn for_language(name: &str) -> Option<Self> {
        let (language, query_str): (tree_sitter::Language, &str) = match name {
            "rust" => (
                tree_sitter_rust::LANGUAGE.into(),
                tree_sitter_rust::HIGHLIGHTS_QUERY,
            ),
            "javascript" => (
                tree_sitter_javascript::LANGUAGE.into(),
                tree_sitter_javascript::HIGHLIGHT_QUERY,
            ),
            "typescript" | "tsx" => (
                tree_sitter_typescript::LANGUAGE_TSX.into(),
                tree_sitter_typescript::HIGHLIGHTS_QUERY,
            ),
            "python" => (
                tree_sitter_python::LANGUAGE.into(),
                tree_sitter_python::HIGHLIGHTS_QUERY,
            ),
            "go" => (
                tree_sitter_go::LANGUAGE.into(),
                tree_sitter_go::HIGHLIGHTS_QUERY,
            ),
            "c" => (
                tree_sitter_c::LANGUAGE.into(),
                tree_sitter_c::HIGHLIGHT_QUERY,
            ),
            "cpp" => (
                tree_sitter_cpp::LANGUAGE.into(),
                tree_sitter_cpp::HIGHLIGHT_QUERY,
            ),
            "json" => (
                tree_sitter_json::LANGUAGE.into(),
                tree_sitter_json::HIGHLIGHTS_QUERY,
            ),
            "bash" => (
                tree_sitter_bash::LANGUAGE.into(),
                tree_sitter_bash::HIGHLIGHT_QUERY,
            ),
            "html" => (
                tree_sitter_html::LANGUAGE.into(),
                tree_sitter_html::HIGHLIGHTS_QUERY,
            ),
            "css" => (
                tree_sitter_css::LANGUAGE.into(),
                tree_sitter_css::HIGHLIGHTS_QUERY,
            ),
            _ => return None,
        };
        let highlight_query = Query::new(&language, query_str).ok()?;
        Some(Self {
            language,
            highlight_query,
        })
    }

    /// Create a highlighter for a file path if its extension is supported.
    pub fn for_path(path: &std::path::Path) -> Option<Self> {
        language_for_path(path).and_then(Self::for_language)
    }

    /// Parse `text` and return highlight spans.
    pub fn highlight(&self, text: &str) -> Vec<HighlightSpan> {
        let mut parser = Parser::new();
        if parser.set_language(&self.language).is_err() {
            return Vec::new();
        }
        let tree = match parser.parse(text, None) {
            Some(t) => t,
            None => return Vec::new(),
        };
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(&self.highlight_query, tree.root_node(), text.as_bytes());
        let mut spans = Vec::new();
        while let Some(m) = matches.next() {
            for capture in m.captures {
                let node = capture.node;
                let capture_name = self.highlight_query.capture_names()[capture.index as usize];
                let kind = capture_kind(capture_name);
                spans.push(HighlightSpan {
                    start: node.start_byte(),
                    end: node.end_byte(),
                    kind,
                });
            }
        }
        spans.sort_by_key(|s| s.start);
        spans
    }
}

fn capture_kind(name: &str) -> HighlightKind {
    match name {
        "comment" => HighlightKind::Comment,
        "keyword" => HighlightKind::Keyword,
        "string" | "string.special" => HighlightKind::String,
        "number" => HighlightKind::Number,
        "function" | "method" | "function.call" | "method.call" => HighlightKind::Function,
        "type" | "type.builtin" => HighlightKind::Type,
        "variable" | "variable.builtin" | "property" => HighlightKind::Variable,
        "operator" => HighlightKind::Operator,
        "punctuation" | "punctuation.bracket" | "punctuation.delimiter" => {
            HighlightKind::Punctuation
        }
        _ => HighlightKind::Other,
    }
}

/// Convenience: detect language from `path` and highlight `text`.
pub fn highlight_text_for_path(path: &std::path::Path, text: &str) -> Vec<HighlightSpan> {
    Highlighter::for_path(path)
        .map(|h| h.highlight(text))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn detects_rust_extension() {
        assert_eq!(language_for_path(Path::new("main.rs")), Some("rust"));
    }

    #[test]
    fn highlights_rust_comment() {
        let h = Highlighter::for_language("rust").expect("rust highlighter");
        let spans = h.highlight("// hello\nfn main() {}");
        let comment = spans.iter().find(|s| s.kind == HighlightKind::Comment);
        assert!(comment.is_some());
    }

    #[test]
    fn detects_go_c_cpp_json_bash_html_css() {
        for (name, lang) in [
            ("main.go", "go"),
            ("lib.c", "c"),
            ("lib.h", "c"),
            ("app.cpp", "cpp"),
            ("app.hpp", "cpp"),
            ("data.json", "json"),
            ("run.sh", "bash"),
            ("index.html", "html"),
            ("style.css", "css"),
        ] {
            assert_eq!(
                language_for_path(Path::new(name)),
                Some(lang),
                "failed for {name}"
            );
        }
    }

    #[test]
    fn detects_dockerfile_as_bash() {
        assert_eq!(language_for_path(Path::new("Dockerfile")), Some("bash"));
    }

    #[test]
    fn every_detected_language_has_a_highlighter() {
        for name in [
            "main.rs", "a.js", "a.ts", "a.tsx", "a.py", "a.go", "a.c", "a.cpp", "a.json", "a.sh",
            "a.html", "a.css",
        ] {
            let lang = language_for_path(Path::new(name)).expect("language");
            assert!(
                Highlighter::for_language(lang).is_some(),
                "no highlighter for {lang} ({name})"
            );
        }
    }

    #[test]
    fn go_highlights_comments() {
        let h = Highlighter::for_language("go").expect("go highlighter");
        let spans = h.highlight("// hello\npackage main\n");
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Comment));
    }

    #[test]
    fn unknown_language_returns_no_highlights() {
        let spans = highlight_text_for_path(Path::new("file.txt"), "hello");
        assert!(spans.is_empty());
    }
}
