//! Cursor and multi-cursor model for Ocelot.
//!
//! A cursor is a caret position plus an optional selection range. Multiple
//! cursors can edit the same buffer in a single transaction.

use crate::{Buffer, Position, Range, TextEdit};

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
}
