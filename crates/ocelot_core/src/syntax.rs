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

/// Detects the language from a file name extension.
pub fn language_for_path(path: &std::path::Path) -> Option<&'static str> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => Some("rust"),
        Some("js") | Some("mjs") | Some("cjs") => Some("javascript"),
        Some("ts") => Some("typescript"),
        Some("tsx") => Some("tsx"),
        Some("py") => Some("python"),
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
    fn unknown_language_returns_no_highlights() {
        let spans = highlight_text_for_path(Path::new("file.txt"), "hello");
        assert!(spans.is_empty());
    }
}
