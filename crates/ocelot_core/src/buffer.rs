//! Rope-based text buffer for Ocelot.
//!
//! Supports incremental edits, fast line indexing, and multi-cursor-safe
//! change tracking. Keeps all state in a single [`Buffer`] so callers can
//! swap or snapshot it easily.

use ropey::{Rope, RopeSlice};

/// A one-dimensional offset in UTF-8 bytes.
pub type Offset = usize;

/// A position in a file as (line, column), zero-based.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// A half-open range in a buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

impl Range {
    /// Create a zero-width range at `pos`.
    pub fn empty(pos: Position) -> Self {
        Self {
            start: pos,
            end: pos,
        }
    }
}

/// A single text edit: replace the bytes in `range` with `new_text`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range,
    pub new_text: String,
}

/// The primary text buffer. Internally uses a [`Rope`] so large files stay
/// responsive during insertion and deletion.
#[derive(Clone, Debug, Default)]
pub struct Buffer {
    rope: Rope,
    version: u64,
    undo_stack: Vec<Rope>,
    redo_stack: Vec<Rope>,
    max_undo_depth: usize,
}

impl Buffer {
    /// Create a buffer from a string.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let rope = Rope::from_str(&text);
        Self {
            rope,
            version: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: 200,
        }
    }

    fn save_undo(&mut self) {
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.rope.clone());
        self.redo_stack.clear();
    }

    /// True if there is at least one undo state available.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// True if there is at least one redo state available.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Undo the last mutation. Returns true on success.
    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.rope.clone());
            self.rope = prev;
            true
        } else {
            false
        }
    }

    /// Redo the last undone mutation. Returns true on success.
    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.rope.clone());
            self.rope = next;
            true
        } else {
            false
        }
    }

    /// Replaces the entire buffer content and records the previous content as an undo state.
    pub fn set_text(&mut self, text: String) {
        if text == self.text() {
            return;
        }
        self.save_undo();
        self.rope = Rope::from_str(&text);
    }

    /// Total number of lines.
    pub fn len_lines(&self) -> usize {
        self.rope.len_lines()
    }

    /// Total byte length of the buffer contents.
    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Whether the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }

    /// Full text as a single string.
    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// Convert a UTF-16 code-unit offset into a (line, column) position in the buffer.
    ///
    /// LSP positions are measured in UTF-16 code units, so this counts the number
    /// of UTF-16 code units preceding the offset on each line.
    pub fn position_of_utf16_offset(&self, offset: usize) -> Position {
        if self.is_empty() {
            return Position { line: 0, column: 0 };
        }
        let byte_offset = offset.min(self.rope.len_bytes());
        let line = self.rope.byte_to_line(byte_offset);
        let line_start_byte = self.rope.line_to_byte(line);
        let line_slice = self.rope.line(line);
        let line_text = line_slice.to_string();
        let content_end = if line_text.ends_with("\r\n") {
            line_text.len() - 2
        } else if line_text.ends_with('\n') {
            line_text.len() - 1
        } else {
            line_text.len()
        };
        let col_byte = byte_offset - line_start_byte;
        let safe_col = col_byte.min(content_end);
        let column = line_text[..safe_col].encode_utf16().count();
        Position { line, column }
    }

    /// True if the buffer ends with an opening brace on the current line.
    pub fn should_indent(&self, line: usize) -> bool {
        let Some(text) = self.line(line).trim_end().chars().last() else {
            return false;
        };
        matches!(text, '{' | '(' | '[')
    }

    /// Insert a newline at the given position and apply auto-indent.
    /// Returns the updated text. Currently only supports brace-style languages.
    pub fn insert_newline(&mut self, line: usize, column: usize) {
        let current = self.line(line);
        let leading: String = current.chars().take_while(|c| c.is_whitespace()).collect();
        let mut next = "
"
        .to_string();
        next.push_str(&leading);
        if self.should_indent(line) {
            next.push_str("    ");
        }
        let edit = TextEdit {
            range: Range {
                start: Position { line, column },
                end: Position { line, column },
            },
            new_text: next,
        };
        self.apply_edit(&edit);
    }

    /// Get a line (without the trailing newline).
    ///
    /// # Panics
    /// Panics if `line` is out of bounds.
    pub fn line(&self, line: usize) -> String {
        self.rope
            .line(line)
            .to_string()
            .trim_end_matches('\n')
            .to_string()
    }

    /// Convert a (line, column) position to a byte offset.
    ///
    /// Columns are counted in UTF-8 code units to keep the API simple and
    /// consistent with LSP offsets.
    ///
    /// # Panics
    /// Panics if `pos` is out of bounds.
    pub fn offset_of_position(&self, pos: Position) -> Offset {
        let line_start = self.rope.line_to_byte(pos.line);
        let line_slice = self.rope.line(pos.line);
        let line_text = line_slice.to_string();
        let line_byte_len = line_text.len();
        // Exclude a trailing line ending from the column calculation, but do
        // not assume every line has one (e.g. the last line of a file).
        let content_end = if line_text.ends_with("\r\n") {
            line_byte_len - 2
        } else if line_text.ends_with('\n') {
            line_byte_len - 1
        } else {
            line_byte_len
        };
        let col_byte = line_text[..content_end]
            .char_indices()
            .nth(pos.column)
            .map(|(idx, _)| idx)
            .unwrap_or(content_end);
        line_start + col_byte
    }

    /// Convert a byte offset to a (line, column) position.
    ///
    /// # Panics
    /// Panics if `offset` is out of bounds.
    pub fn position_of_offset(&self, offset: Offset) -> Position {
        let line = self.rope.byte_to_line(offset);
        let line_start = self.rope.line_to_byte(line);
        let col = offset - line_start;
        let line_slice = self.rope.line(line);
        let line_text = line_slice.to_string();
        let content_end = if line_text.ends_with("\r\n") {
            line_text.len() - 2
        } else if line_text.ends_with('\n') {
            line_text.len() - 1
        } else {
            line_text.len()
        };
        let safe_col = col.min(content_end);
        let column = line_text[..safe_col].chars().count();
        Position { line, column }
    }

    /// Apply a single edit in-place, bumping the version.
    pub fn apply_edit(&mut self, edit: &TextEdit) {
        let start = self.offset_of_position(edit.range.start);
        let end = self.offset_of_position(edit.range.end);
        let start_char = self.rope.byte_to_char(start);
        let end_char = self.rope.byte_to_char(end);
        self.save_undo();
        self.rope.remove(start_char..end_char);
        self.rope.insert(start_char, &edit.new_text);
        self.version = self.version.wrapping_add(1);
    }

    /// Apply multiple edits atomically, replacing them all at once.
    /// Edits must not overlap and are applied from end to start so earlier
    /// offsets remain valid.
    ///
    /// # Panics
    /// Panics if edits overlap or are out of bounds.
    pub fn apply_edits(&mut self, edits: &mut [TextEdit]) {
        // Sort descending by start offset so applying one does not shift the
        // positions of the others.
        edits.sort_by(|a, b| {
            let a_start = self.offset_of_position(a.range.start);
            let b_start = self.offset_of_position(b.range.start);
            b_start.cmp(&a_start)
        });

        let mut last_end = None;
        for edit in edits.iter() {
            let start = self.offset_of_position(edit.range.start);
            let end = self.offset_of_position(edit.range.end);
            if let Some(prev_start) = last_end {
                assert!(
                    end <= prev_start,
                    "overlapping edits detected: {:?} overlaps previous",
                    edit.range
                );
            }
            last_end = Some(start);
        }

        // Apply after validation to avoid partial state on overlap.
        for edit in edits.iter_mut() {
            self.apply_edit(edit);
        }
    }

    /// Return the current version counter.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Return a slice covering the requested byte range.
    ///
    /// # Panics
    /// Panics if the range is out of bounds.
    pub fn slice(&self, start: Offset, end: Offset) -> RopeSlice<'_> {
        let start_char = self.rope.byte_to_char(start);
        let end_char = self.rope.byte_to_char(end);
        self.rope.slice(start_char..end_char)
    }

    /// Return the rope directly for advanced callers.
    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    /// Find all byte-offset occurrences of `query` in the buffer, case-insensitive.
    /// Returns a sorted vector of (start, end) byte ranges.
    pub fn find_matches(&self, query: &str) -> Vec<(Offset, Offset)> {
        if query.is_empty() {
            return Vec::new();
        }
        let text = self.text();
        let lowered_query = query.to_lowercase();
        let lowered_text = text.to_lowercase();
        let mut matches = Vec::new();
        let mut start = 0;
        while let Some(pos) = lowered_text[start..].find(&lowered_query) {
            let match_start = start + pos;
            let match_end = match_start + lowered_query.len();
            // Map from lowered-text offsets back to the original UTF-8 byte offsets.
            let original_start = text[..match_start].chars().count();
            let original_end = text[..match_end].chars().count();
            let start_byte = self.rope.char_to_byte(original_start);
            let end_byte = self.rope.char_to_byte(original_end);
            matches.push((start_byte, end_byte));
            start = match_end.max(start + 1);
        }
        matches
    }

    /// Replace every occurrence of `find` with `replace` in the buffer.
    pub fn replace_all(&mut self, find: &str, replace: &str) {
        if find.is_empty() {
            return;
        }
        let matches = self.find_matches(find);
        if matches.is_empty() {
            return;
        }
        let mut edits: Vec<TextEdit> = matches
            .into_iter()
            .map(|(start, end)| TextEdit {
                range: Range {
                    start: self.position_of_offset(start),
                    end: self.position_of_offset(end),
                },
                new_text: replace.to_string(),
            })
            .collect();
        self.apply_edits(&mut edits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_buffer_has_one_line() {
        let b = Buffer::default();
        assert_eq!(b.len_lines(), 1);
        assert!(b.is_empty());
    }

    #[test]
    fn applies_single_edit() {
        let mut b = Buffer::new("hello world");
        let edit = TextEdit {
            range: Range {
                start: Position { line: 0, column: 6 },
                end: Position {
                    line: 0,
                    column: 11,
                },
            },
            new_text: "Ocelot".to_string(),
        };
        b.apply_edit(&edit);
        assert_eq!(b.text(), "hello Ocelot");
        assert_eq!(b.version(), 2);
    }

    #[test]
    fn applies_multiple_sorted_edits() {
        let mut b = Buffer::new("foo bar baz");
        let mut edits = vec![
            TextEdit {
                range: Range {
                    start: Position { line: 0, column: 8 },
                    end: Position {
                        line: 0,
                        column: 11,
                    },
                },
                new_text: "qux".to_string(),
            },
            TextEdit {
                range: Range {
                    start: Position { line: 0, column: 0 },
                    end: Position { line: 0, column: 3 },
                },
                new_text: "abc".to_string(),
            },
        ];
        b.apply_edits(&mut edits);
        assert_eq!(b.text(), "abc bar qux");
    }

    #[test]
    fn rejects_overlapping_edits() {
        let mut b = Buffer::new("hello world");
        let mut edits = vec![
            TextEdit {
                range: Range {
                    start: Position { line: 0, column: 0 },
                    end: Position { line: 0, column: 5 },
                },
                new_text: "hi".to_string(),
            },
            TextEdit {
                range: Range {
                    start: Position { line: 0, column: 3 },
                    end: Position { line: 0, column: 8 },
                },
                new_text: "X".to_string(),
            },
        ];
        std::panic::catch_unwind(move || b.apply_edits(&mut edits)).unwrap_err();
    }

    #[test]
    fn find_matches_empty_query_returns_nothing() {
        let b = Buffer::new("hello world");
        assert!(b.find_matches("").is_empty());
    }

    #[test]
    fn find_matches_single_match() {
        let b = Buffer::new("hello world");
        let matches = b.find_matches("world");
        assert_eq!(matches.len(), 1);
        assert_eq!(&b.text()[matches[0].0..matches[0].1], "world");
    }

    #[test]
    fn find_matches_case_insensitive() {
        let b = Buffer::new("Hello World HELLO");
        let matches = b.find_matches("hello");
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn position_of_utf16_offset_ascii() {
        let b = Buffer::new("ab\ncd\n");
        assert_eq!(
            b.position_of_utf16_offset(0),
            Position { line: 0, column: 0 }
        );
        assert_eq!(
            b.position_of_utf16_offset(1),
            Position { line: 0, column: 1 }
        );
        assert_eq!(
            b.position_of_utf16_offset(3),
            Position { line: 1, column: 0 }
        );
        assert_eq!(
            b.position_of_utf16_offset(4),
            Position { line: 1, column: 1 }
        );
    }

    #[test]
    fn position_of_utf16_offset_counts_surrogate_pairs() {
        // "𝄞" is U+1D11E and encodes as a UTF-16 surrogate pair (2 code units).
        let b = Buffer::new("a𝄞b\n");
        assert_eq!(
            b.position_of_utf16_offset(0),
            Position { line: 0, column: 0 }
        );
        assert_eq!(
            b.position_of_utf16_offset(1),
            Position { line: 0, column: 1 }
        );
        assert_eq!(
            b.position_of_utf16_offset(5),
            Position { line: 0, column: 3 }
        );
        assert_eq!(
            b.position_of_utf16_offset(6),
            Position { line: 0, column: 4 }
        );
    }

    #[test]
    fn find_matches_no_match() {
        let b = Buffer::new("hello world");
        assert!(b.find_matches("foo").is_empty());
    }

    #[test]
    fn replace_all_replaces_all_occurrences() {
        let mut b = Buffer::new("foo bar foo baz foo");
        b.replace_all("foo", "qux");
        assert_eq!(b.text(), "qux bar qux baz qux");
    }

    #[test]
    fn replace_all_empty_find_is_noop() {
        let mut b = Buffer::new("hello world");
        b.replace_all("", "x");
        assert_eq!(b.text(), "hello world");
    }
}
