//! Cursor and multi-cursor model for Ocelot.
//!
//! A cursor is a caret position plus an optional selection range. Multiple
//! cursors can edit the same buffer in a single transaction.

use crate::{Buffer, Position, Range, SearchOptions, TextEdit};

/// A single cursor: caret position and optional selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    /// The caret position. When `anchor` differs, this is the active end.
    pub pos: Position,
    /// Start of the selection. If equal to , there is no selection.
    pub anchor: Position,
}

impl Cursor {
    /// Create a cursor at  with no selection.
    pub fn new(pos: Position) -> Self {
        Self { pos, anchor: pos }
    }

    /// The selected range, ordered from anchor to pos.
    pub fn selection_range(&self) -> Range {
        let (start, end) = if self.anchor.line < self.pos.line
            || (self.anchor.line == self.pos.line && self.anchor.column <= self.pos.column)
        {
            (self.anchor, self.pos)
        } else {
            (self.pos, self.anchor)
        };
        Range { start, end }
    }

    /// True when the cursor has a non-empty selection.
    pub fn has_selection(&self) -> bool {
        self.anchor != self.pos
    }

    /// Create a cursor selecting `range`: anchor at the start, caret at the end.
    pub fn select_range(range: Range) -> Self {
        Self {
            anchor: range.start,
            pos: range.end,
        }
    }

    /// The selected text, or `None` when there is no selection.
    pub fn selected_text(&self, buffer: &Buffer) -> Option<String> {
        if !self.has_selection() {
            return None;
        }
        let range = self.selection_range();
        let start = buffer.offset_of_position(range.start);
        let end = buffer.offset_of_position(range.end);
        Some(buffer.slice(start, end).to_string())
    }
}

/// A collection of cursors that operate on a single buffer.
#[derive(Clone, Debug, Default)]
pub struct CursorSet {
    /// Primary cursor is always index 0.
    cursors: Vec<Cursor>,
}

impl CursorSet {
    /// Create with a single cursor at .
    pub fn single(pos: Position) -> Self {
        Self {
            cursors: vec![Cursor::new(pos)],
        }
    }

    /// Number of active cursors.
    pub fn len(&self) -> usize {
        self.cursors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cursors.is_empty()
    }

    /// All cursors in primary-first order.
    pub fn cursors(&self) -> &[Cursor] {
        &self.cursors
    }

    /// Mutable access for the caller to update positions.
    pub fn cursors_mut(&mut self) -> &mut Vec<Cursor> {
        &mut self.cursors
    }

    /// Add a cursor unless one already exists at the exact position.
    pub fn add(&mut self, cursor: Cursor) {
        if !self.cursors.iter().any(|c| c.pos == cursor.pos) {
            self.cursors.push(cursor);
            self.cursors.sort_by(|a, b| {
                a.pos
                    .line
                    .cmp(&b.pos.line)
                    .then_with(|| a.pos.column.cmp(&b.pos.column))
            });
        }
    }

    /// Remove all but the primary cursor.
    pub fn clear_secondary(&mut self) {
        self.cursors.truncate(1);
    }

    /// Add a cursor selecting each match of `pattern` in `buffer`, honoring
    /// `opts`. The first match becomes the primary (index 0) cursor. Returns
    /// false when the pattern is invalid or matches nothing.
    pub fn select_all_matches(
        &mut self,
        buffer: &Buffer,
        pattern: &str,
        opts: &SearchOptions,
    ) -> bool {
        let Ok(matches) = buffer.find_matches_with(pattern, opts) else {
            return false;
        };
        if matches.is_empty() {
            return false;
        }
        self.cursors = matches
            .iter()
            .map(|&(start, end)| Cursor::select_range(buffer.range_of_offsets(start, end)))
            .collect();
        true
    }

    /// Number of cursors whose selection equals `range` (used to guard
    /// replace-one against already-replaced selections).
    pub fn count_selections_matching(&self, range: Range) -> usize {
        self.cursors
            .iter()
            .filter(|c| c.has_selection() && c.selection_range() == range)
            .count()
    }

    /// Apply the same text insertion at every cursor position.
    /// Selections are replaced first if present.
    pub fn insert_at_each(&self, buffer: &mut Buffer, text: &str) {
        let mut edits: Vec<TextEdit> = self
            .cursors
            .iter()
            .map(|cursor| {
                let range = if cursor.has_selection() {
                    cursor.selection_range()
                } else {
                    Range::empty(cursor.pos)
                };
                TextEdit {
                    range,
                    new_text: text.to_string(),
                }
            })
            .collect();
        buffer.apply_edits(&mut edits);
    }

    /// Delete one character before each cursor (backspace).
    pub fn backspace_at_each(&self, buffer: &mut Buffer) {
        let mut edits: Vec<TextEdit> = self
            .cursors
            .iter()
            .filter_map(|cursor| {
                let end = if cursor.has_selection() {
                    cursor.selection_range().start
                } else {
                    let pos = cursor.pos;
                    if pos.column == 0 {
                        if pos.line == 0 {
                            return None;
                        }
                        let prev_line = pos.line - 1;
                        let prev_len = buffer.line(prev_line).chars().count();
                        Position {
                            line: prev_line,
                            column: prev_len,
                        }
                    } else {
                        Position {
                            line: pos.line,
                            column: pos.column - 1,
                        }
                    }
                };
                Some(TextEdit {
                    range: Range {
                        start: end,
                        end: cursor.pos,
                    },
                    new_text: String::new(),
                })
            })
            .collect();
        if !edits.is_empty() {
            buffer.apply_edits(&mut edits);
        }
    }

    /// Delete one character after each cursor (delete key).
    pub fn delete_at_each(&self, buffer: &mut Buffer) {
        let mut edits: Vec<TextEdit> = self
            .cursors
            .iter()
            .filter_map(|cursor| {
                let end = if cursor.has_selection() {
                    cursor.selection_range().end
                } else {
                    let line_text = buffer.line(cursor.pos.line);
                    let line_len = line_text.chars().count();
                    if cursor.pos.column >= line_len {
                        let total_lines = buffer.len_lines();
                        if cursor.pos.line + 1 >= total_lines {
                            return None;
                        }
                        Position {
                            line: cursor.pos.line + 1,
                            column: 0,
                        }
                    } else {
                        Position {
                            line: cursor.pos.line,
                            column: cursor.pos.column + 1,
                        }
                    }
                };
                Some(TextEdit {
                    range: Range {
                        start: cursor.pos,
                        end,
                    },
                    new_text: String::new(),
                })
            })
            .collect();
        if !edits.is_empty() {
            buffer.apply_edits(&mut edits);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_at_two_cursors() {
        let mut b = Buffer::new(
            "ab
cd
",
        );
        let mut cs = CursorSet::single(Position { line: 0, column: 1 });
        cs.add(Cursor::new(Position { line: 1, column: 1 }));
        cs.insert_at_each(&mut b, "X");
        assert_eq!(
            b.text(),
            "aXb
cXd
"
        );
    }

    #[test]
    fn backspace_removes_char_at_each_cursor() {
        let mut b = Buffer::new(
            "ab
cd
",
        );
        let mut cs = CursorSet::single(Position { line: 0, column: 1 });
        cs.add(Cursor::new(Position { line: 1, column: 1 }));
        cs.backspace_at_each(&mut b);
        assert_eq!(
            b.text(),
            "b
d
"
        );
    }

    #[test]
    fn delete_removes_char_after_each_cursor() {
        let mut b = Buffer::new(
            "ab
cd
",
        );
        let mut cs = CursorSet::single(Position { line: 0, column: 0 });
        cs.add(Cursor::new(Position { line: 1, column: 0 }));
        cs.delete_at_each(&mut b);
        assert_eq!(
            b.text(),
            "b
d
"
        );
    }

    #[test]
    fn select_all_matches_creates_cursor_per_match() {
        let b = Buffer::new("foo bar foo\nfoo");
        let mut cs = CursorSet::single(Position { line: 0, column: 0 });
        assert!(cs.select_all_matches(&b, "foo", &SearchOptions::default()));
        assert_eq!(cs.len(), 3);
        let primary = &cs.cursors()[0];
        assert_eq!(
            primary.selection_range().start,
            Position { line: 0, column: 0 }
        );
        assert_eq!(
            primary.selection_range().end,
            Position { line: 0, column: 3 }
        );
        assert_eq!(primary.selected_text(&b).as_deref(), Some("foo"));
    }

    #[test]
    fn select_all_matches_honors_whole_word() {
        let b = Buffer::new("cat catcat");
        let mut cs = CursorSet::single(Position { line: 0, column: 0 });
        let opts = SearchOptions {
            whole_word: true,
            ..SearchOptions::default()
        };
        assert!(cs.select_all_matches(&b, "cat", &opts));
        assert_eq!(cs.len(), 1);
        assert_eq!(
            cs.cursors()[0].selection_range().start,
            Position { line: 0, column: 0 }
        );
    }

    #[test]
    fn select_all_matches_invalid_pattern_returns_false() {
        let b = Buffer::new("cat");
        let mut cs = CursorSet::single(Position { line: 0, column: 0 });
        let opts = SearchOptions {
            regex: true,
            ..SearchOptions::default()
        };
        assert!(!cs.select_all_matches(&b, "[", &opts));
        assert_eq!(cs.len(), 1); // untouched
    }

    #[test]
    fn select_all_matches_no_match_returns_false() {
        let b = Buffer::new("cat");
        let mut cs = CursorSet::single(Position { line: 0, column: 0 });
        assert!(!cs.select_all_matches(&b, "dog", &SearchOptions::default()));
        assert_eq!(cs.len(), 1);
    }

    #[test]
    fn selected_text_none_without_selection() {
        let b = Buffer::new("hello");
        let c = Cursor::new(Position { line: 0, column: 2 });
        assert_eq!(c.selected_text(&b), None);
    }

    #[test]
    fn count_selections_matching_detects_existing_selection() {
        let mut cs = CursorSet::single(Position { line: 0, column: 0 });
        cs.add(Cursor::select_range(Range {
            start: Position { line: 0, column: 0 },
            end: Position { line: 0, column: 3 },
        }));
        let range = Range {
            start: Position { line: 0, column: 0 },
            end: Position { line: 0, column: 3 },
        };
        assert_eq!(cs.count_selections_matching(range), 1);
        let other = Range {
            start: Position { line: 0, column: 4 },
            end: Position { line: 0, column: 7 },
        };
        assert_eq!(cs.count_selections_matching(other), 0);
    }
}
