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

/// A collapsible region of a document.
///
/// Expressed in whole lines, because that is the unit the editor renders and the unit the
/// gutter draws its toggle against. `start_line` stays visible when the region is collapsed
/// and `end_line` is the last hidden line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldRegion {
    /// First line of the region; remains visible when collapsed.
    pub start_line: usize,
    /// Last line of the region; hidden when collapsed.
    pub end_line: usize,
    /// The tree-sitter node kind this region came from, e.g. `"block"`.
    pub kind: &'static str,
}

/// Smallest number of lines a region must span to be worth folding.
///
/// A region that spans a single line has nothing to hide, and offering a toggle for it
/// would just be noise in the gutter.
const MIN_FOLD_LINES: usize = 2;

/// Node kinds treated as foldable even when a language's grammar nests them deeply.
///
/// Folding is driven by node span rather than by a per-language list, so this only exists to
/// keep obviously-uninteresting nodes (a single identifier, a string literal that happens to
/// be wrapped) from becoming their own regions.
fn is_foldable_kind(kind: &str) -> bool {
    !matches!(
        kind,
        "identifier"
            | "string"
            | "string_literal"
            | "char_literal"
            | "comment"
            | "line_comment"
            | "block_comment"
            | "integer"
            | "float"
            | "number"
            // Generic wrappers that only ever contain the construct they wrap. They share
            // the wrapped node's span exactly, so keeping them would label the gutter toggle
            // "expression_statement" for what the user sees as an `if`.
            | "expression_statement"
            // JSON: every value in an object is a `pair`. Folding each one individually
            // fills the gutter with toggles; the enclosing `object`/`array` is the useful
            // fold.
            | "pair"
    )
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

    /// Compute the collapsible regions of `text`.
    ///
    /// Reuses this highlighter's grammar, so folding and highlighting can never disagree
    /// about how the document parses. Regions are returned sorted by start line and do not
    /// overlap: a nested region wholly contained in an outer one is dropped, because folding
    /// the outer region already hides it and the gutter would otherwise stack toggles on one
    /// line.
    pub fn fold_regions(&self, text: &str) -> Vec<FoldRegion> {
        let mut parser = Parser::new();
        if parser.set_language(&self.language).is_err() {
            return Vec::new();
        }
        let Some(tree) = parser.parse(text, None) else {
            return Vec::new();
        };

        // Byte offset of the start of each line, so a node's byte span can be turned into a
        // line span without rescanning the text per node.
        let line_starts = line_start_offsets(text);
        let mut regions: Vec<FoldRegion> = Vec::new();
        collect_fold_regions(tree.root_node(), &line_starts, &mut regions);

        regions.sort_by_key(|r| (r.start_line, r.end_line));
        drop_nested_regions(regions)
    }
}

/// Byte offset at which each line begins.
///
/// Always has at least one entry, so line 0 exists even for empty text.
fn line_start_offsets(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (idx, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(idx + 1);
        }
    }
    starts
}

/// Index of the line containing `byte`, given the line start offsets.
fn line_of_offset(starts: &[usize], byte: usize) -> usize {
    match starts.binary_search(&byte) {
        Ok(exact) => exact,
        Err(insert_at) => insert_at.saturating_sub(1),
    }
}

/// Walk the tree and record a region for every multi-line foldable node.
///
/// Iterative with an explicit stack rather than recursive: a deeply nested source file would
/// otherwise risk exhausting the call stack, and the traversal needs a hard bound anyway.
/// Every named node is visited, so nested constructs each get their own region; overlaps are
/// resolved afterwards by `drop_nested_regions`.
fn collect_fold_regions(
    root: tree_sitter::Node<'_>,
    line_starts: &[usize],
    out: &mut Vec<FoldRegion>,
) {
    /// Upper bound on nodes visited per document, so a pathological file cannot stall the UI.
    const MAX_NODES: usize = 50_000;

    // Depth-first over a cursor, treating `descend` as "just arrived at this node".
    let mut cursor = root.walk();
    let mut visited = 0usize;
    let mut descend = true;
    loop {
        visited += 1;
        if visited > MAX_NODES {
            return;
        }

        if descend {
            let node = cursor.node();
            // The root node spans the whole document. Treating it as a fold would both
            // hide the entire file and, because it contains every other region, cause
            // `drop_nested_regions` to discard all of them.
            if node.id() != root.id() && node.child_count() > 0 && is_foldable_kind(node.kind()) {
                let start_line = line_of_offset(line_starts, node.start_byte());
                let end_line = line_of_offset(line_starts, node.end_byte());
                if end_line >= start_line + MIN_FOLD_LINES - 1 {
                    out.push(FoldRegion {
                        start_line,
                        end_line,
                        kind: node.kind(),
                    });
                }
            }
            if cursor.goto_first_child() {
                continue;
            }
        }

        // No child to enter (or we just came back up): try a sibling, else climb.
        if cursor.goto_next_sibling() {
            descend = true;
            continue;
        }
        loop {
            if !cursor.goto_parent() {
                return;
            }
            if cursor.goto_next_sibling() {
                descend = true;
                break;
            }
        }
    }
}

/// Resolve duplicate and identical-start regions, keeping genuinely nested ones.
///
/// Input must be sorted by start line. Two regions that begin on the same line are a genuine
/// conflict -- the gutter can only draw one toggle there -- so the longer one wins, since it
/// hides more. Regions that merely overlap in line range but start on different lines are
/// kept: an `if` inside a `fn` must stay independently collapsible, which is what VS Code and
/// Eclipse do.
///
/// Duplicate (start, end) pairs are collapsed, so one construct reached by two node paths
/// does not produce two toggles.
fn drop_nested_regions(sorted: Vec<FoldRegion>) -> Vec<FoldRegion> {
    let mut kept: Vec<FoldRegion> = Vec::with_capacity(sorted.len());
    for region in sorted {
        match kept.last_mut() {
            // Same start line: keep whichever reaches further.
            Some(last) if region.start_line == last.start_line => {
                if region.end_line > last.end_line {
                    *last = region;
                }
            }
            // Exact duplicate span reached by a different path.
            Some(last)
                if region.start_line == last.start_line && region.end_line == last.end_line => {}
            _ => kept.push(region),
        }
    }
    kept
}

/// Convenience: detect language from `path` and list its fold regions.
pub fn fold_regions_for_path(path: &std::path::Path, text: &str) -> Vec<FoldRegion> {
    Highlighter::for_path(path)
        .map(|h| h.fold_regions(text))
        .unwrap_or_default()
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

    fn rust_regions(src: &str) -> Vec<FoldRegion> {
        fold_regions_for_path(Path::new("x.rs"), src)
    }

    #[test]
    fn a_function_body_is_foldable() {
        let src = "fn f() {\n    let a = 1;\n    let b = 2;\n}\n";
        let regions = rust_regions(src);
        assert!(
            regions.iter().any(|r| r.start_line == 0 && r.end_line == 3),
            "expected the function to fold over its whole body, got {regions:?}"
        );
    }

    #[test]
    fn a_nested_construct_stays_independently_foldable() {
        // The point of keeping nested regions: folding the `fn` must not be the only
        // option, or an inner `if` cannot be collapsed on its own.
        let src = "fn outer() {\n    let x = 1;\n    if x > 0 {\n        a();\n    }\n}\n";
        let regions = rust_regions(src);
        assert!(
            regions.iter().any(|r| r.start_line == 2 && r.end_line == 4),
            "the inner if should be its own region, got {regions:?}"
        );
        assert!(
            regions.iter().any(|r| r.start_line == 0 && r.end_line == 5),
            "the outer fn should still be a region, got {regions:?}"
        );
    }

    #[test]
    fn the_whole_document_is_never_a_region() {
        // A root-spanning region would hide the entire file and, being the outermost
        // container, previously caused every inner region to be discarded.
        let src = "#[derive(Debug)]\nstruct S {\n    a: u32,\n    b: u32,\n}\n\nfn f() {\n    g();\n    h();\n}\n";
        let regions = rust_regions(src);
        assert!(!regions.is_empty());
        assert!(
            !regions.iter().any(|r| r.start_line == 0 && r.end_line == 9),
            "no region should cover the whole file, got {regions:?}"
        );
    }

    #[test]
    fn regions_are_sorted_and_never_share_a_start_line() {
        let src = "fn a() {\n    if x {\n        y();\n    }\n}\nfn b() {\n    z();\n    w();\n}\n";
        let regions = rust_regions(src);
        assert!(!regions.is_empty());
        for pair in regions.windows(2) {
            assert!(
                pair[0].start_line < pair[1].start_line,
                "regions must be sorted with no duplicate start lines: {regions:?}"
            );
        }
    }

    #[test]
    fn every_region_hides_at_least_one_line() {
        let src = "fn f() {\n    a();\n    b();\n}\n";
        for r in rust_regions(src) {
            assert!(
                r.end_line > r.start_line,
                "a region that hides nothing is noise: {r:?}"
            );
        }
    }

    #[test]
    fn empty_and_one_line_documents_have_no_regions() {
        assert!(rust_regions("").is_empty());
        assert!(rust_regions("fn f() {}").is_empty());
        assert!(rust_regions("\n").is_empty());
    }

    #[test]
    fn an_unparseable_document_does_not_panic() {
        // Deliberately broken input; folding must degrade to fewer/no regions, never panic.
        for src in ["fn f( {", "}}}", "\u{0}\u{1}\u{2}", "fn f() {\n   "] {
            let _ = rust_regions(src);
        }
    }

    #[test]
    fn json_folds_objects_and_arrays_not_every_pair() {
        let src = "{\n  \"a\": {\n    \"b\": [\n      1,\n      2\n    ]\n  }\n}\n";
        let regions = fold_regions_for_path(Path::new("x.json"), src);
        assert!(regions.iter().any(|r| r.kind == "object"));
        assert!(regions.iter().any(|r| r.kind == "array"));
        assert!(
            !regions.iter().any(|r| r.kind == "pair"),
            "individual pairs are gutter noise: {regions:?}"
        );
    }

    #[test]
    fn python_and_javascript_bodies_fold() {
        let py = fold_regions_for_path(
            Path::new("x.py"),
            "def f():\n    if True:\n        a()\n        b()\n",
        );
        assert!(!py.is_empty(), "python should fold a function body");
        let js = fold_regions_for_path(
            Path::new("x.js"),
            "function f() {\n  if (a) {\n    g();\n  }\n}\n",
        );
        assert!(!js.is_empty(), "javascript should fold a function body");
    }

    #[test]
    fn an_unknown_extension_has_no_regions_rather_than_an_error() {
        assert!(fold_regions_for_path(Path::new("x.zzz"), "some text\nmore\n").is_empty());
    }

    #[test]
    fn region_lines_stay_within_the_document() {
        // Out-of-range lines would index past the buffer when the editor renders them.
        let src = "fn f() {\n    a();\n    b();\n}\n";
        let total_lines = src.lines().count() + 1;
        for r in rust_regions(src) {
            assert!(
                r.end_line < total_lines,
                "region {r:?} exceeds {total_lines} lines"
            );
        }
    }

    #[test]
    fn a_very_deep_document_is_bounded_and_does_not_overflow_the_stack() {
        // The collector is iterative and capped; this must return, not recurse to a crash.
        let mut src = String::new();
        for i in 0..2000 {
            src.push_str(&format!("fn f{i}() {{\n"));
        }
        for _ in 0..2000 {
            src.push_str("}\n");
        }
        let regions = rust_regions(&src);
        assert!(regions.len() <= 50_000);
    }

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
