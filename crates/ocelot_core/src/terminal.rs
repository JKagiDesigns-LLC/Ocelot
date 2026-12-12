//! Terminal screen model: a plain character grid with bounded scrollback.
//!
//! This is pure logic: no PTY, no IO, no UI. The PTY worker and the egui panel
//! feed bytes in and read the grid back out.

use std::collections::VecDeque;

/// Maximum number of scrolled-off lines kept in the scrollback buffer.
pub const MAX_SCROLLBACK: usize = 5000;

/// A single character cell of the terminal grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The character displayed in this cell.
    pub ch: char,
    /// Optional RGB foreground colour.
    pub fg: Option<(u8, u8, u8)>,
    /// Whether the cell is rendered in bold.
    pub bold: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: None,
            bold: false,
        }
    }
}

/// A fixed-size character grid with a bounded scrollback buffer.
#[derive(Clone, Debug)]
pub struct TerminalGrid {
    /// Number of columns (characters per row).
    pub cols: usize,
    /// Number of visible rows.
    pub rows: usize,
    /// The visible rows, each of `cols` cells.
    lines: Vec<Vec<Cell>>,
    /// Lines that scrolled off the top, oldest first, capped at [`MAX_SCROLLBACK`].
    scrollback: VecDeque<Vec<Cell>>,
    /// Cursor column position.
    cursor_col: usize,
    /// Cursor row position.
    cursor_row: usize,
}

impl TerminalGrid {
    /// Creates an empty grid of `cols` columns and `rows` visible lines.
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        Self {
            cols,
            rows,
            lines: vec![vec![Cell::default(); cols]; rows],
            scrollback: VecDeque::new(),
            cursor_col: 0,
            cursor_row: 0,
        }
    }

    /// Resizes the visible grid, preserving content and clipping what no longer fits.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let keep = self.lines.len().min(rows);
        self.lines.truncate(keep);
        for line in &mut self.lines {
            line.truncate(cols);
            line.resize(cols, Cell::default());
        }
        self.lines.resize(rows, vec![Cell::default(); cols]);
        self.cols = cols;
        self.rows = rows;
        self.cursor_col = self.cursor_col.min(cols.saturating_sub(1));
        self.cursor_row = self.cursor_row.min(rows.saturating_sub(1));
    }

    /// The visible rows.
    pub fn rows(&self) -> &[Vec<Cell>] {
        &self.lines
    }

    /// Writes `ch` at the cursor and advances it, wrapping and scrolling as needed.
    pub fn put_char(&mut self, ch: char) {
        if self.cursor_col >= self.cols {
            self.cursor_col = 0;
            self.cursor_row += 1;
        }
        if self.cursor_row >= self.rows {
            self.scroll_up();
            self.cursor_row = self.rows - 1;
        }
        self.lines[self.cursor_row][self.cursor_col] = Cell {
            ch,
            fg: None,
            bold: false,
        };
        self.cursor_col += 1;
    }

    /// Writes a string, treating `\n` as a newline and ignoring `\r`.
    pub fn write_str(&mut self, s: &str) {
        for ch in s.chars() {
            match ch {
                '\n' => {
                    self.cursor_col = 0;
                    self.cursor_row += 1;
                    if self.cursor_row >= self.rows {
                        self.scroll_up();
                        self.cursor_row = self.rows - 1;
                    }
                }
                '\r' => {}
                _ => self.put_char(ch),
            }
        }
    }

    /// Moves the cursor by `dr` rows and `dc` columns, clamping to the viewport.
    ///
    /// Negative deltas move up/left. Out-of-range moves stop at the edge rather
    /// than wrapping, matching the usual terminal behaviour.
    pub fn move_cursor(&mut self, dr: i32, dc: i32) {
        let max_row = self.rows.saturating_sub(1) as i32;
        let max_col = self.cols.saturating_sub(1) as i32;
        self.cursor_row = (self.cursor_row as i32 + dr).clamp(0, max_row) as usize;
        self.cursor_col = (self.cursor_col as i32 + dc).clamp(0, max_col) as usize;
    }

    /// The current cursor column (zero based).
    pub fn cursor_col(&self) -> usize {
        self.cursor_col
    }

    /// The current cursor row (zero based).
    pub fn cursor_row(&self) -> usize {
        self.cursor_row
    }

    /// Moves the cursor to a zero-based column, clamping to the viewport.
    pub fn set_cursor(&mut self, row: usize, col: usize) {
        self.cursor_row = row.min(self.rows.saturating_sub(1));
        self.cursor_col = col.min(self.cols.saturating_sub(1));
    }

    /// Moves the cursor back to column 0 of the current row (carriage return).
    pub fn carriage_return(&mut self) {
        self.cursor_col = 0;
    }

    /// Moves the cursor one column left, stopping at column 0 (backspace).
    pub fn backspace(&mut self) {
        self.cursor_col = self.cursor_col.saturating_sub(1);
    }

    /// Erases `count` cells of the current row starting at the cursor.
    ///
    /// Erased cells are blanked but keep no colour. Used by `CSI K`; the part
    /// of the line past the viewport is simply not touched.
    pub fn erase_line_from_cursor(&mut self, count: Option<usize>) {
        let row = self.cursor_row;
        let end = match count {
            Some(n) => (self.cursor_col + n).min(self.cols),
            None => self.cols,
        };
        for col in self.cursor_col..end {
            self.lines[row][col] = Cell::default();
        }
    }

    /// Number of lines currently held in the scrollback buffer.
    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    /// Blanks the visible grid; the scrollback buffer is left untouched.
    pub fn clear(&mut self) {
        for line in &mut self.lines {
            line.clear();
            line.resize(self.cols, Cell::default());
        }
        self.cursor_col = 0;
        self.cursor_row = 0;
    }

    /// Moves the top visible line into the scrollback buffer.
    fn scroll_up(&mut self) {
        let line = self.lines.remove(0);
        self.scrollback.push_back(line);
        if self.scrollback.len() > MAX_SCROLLBACK {
            self.scrollback.pop_front();
        }
        self.lines.push(vec![Cell::default(); self.cols]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_text(line: &[Cell]) -> String {
        line.iter().map(|c| c.ch).collect()
    }

    fn grid_text(grid: &TerminalGrid) -> String {
        grid.rows()
            .iter()
            .map(|l| line_text(l))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn wraps_at_column_boundary() {
        let mut grid = TerminalGrid::new(4, 3);
        grid.write_str("abcdef");
        assert_eq!(line_text(&grid.rows()[0]), "abcd");
        assert_eq!(line_text(&grid.rows()[1]), "ef  ");
        // No scrolling happened: the wrap stayed inside the viewport.
        assert_eq!(grid.scrollback_len(), 0);
    }

    #[test]
    fn scroll_pushes_line_into_scrollback() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.write_str("aaaa\nbbbb\ncccc");
        assert_eq!(grid.scrollback_len(), 1);
        // The top visible line is now "bbbb", "aaaa" scrolled off.
        assert_eq!(line_text(&grid.rows()[0]), "bbbb");
        assert_eq!(line_text(&grid.rows()[1]), "cccc");
    }

    #[test]
    fn scrollback_is_bounded() {
        let mut grid = TerminalGrid::new(10, 2);
        for _ in 0..20_000 {
            grid.put_char('x');
        }
        // 20000 chars is 2000 rows of 10; the 2 visible ones stay, 1998 scroll off.
        assert_eq!(grid.scrollback_len(), 1_998);
        assert!(grid.scrollback_len() <= MAX_SCROLLBACK);
    }

    #[test]
    fn resize_preserves_text_prefix() {
        let mut grid = TerminalGrid::new(6, 4);
        grid.write_str("hello\nworld\nthird\nfourth");
        grid.resize(3, 2);
        assert_eq!(grid.cols, 3);
        assert_eq!(grid.rows, 2);
        assert_eq!(line_text(&grid.rows()[0]), "hel");
        assert_eq!(line_text(&grid.rows()[1]), "wor");
        grid.resize(8, 4);
        assert_eq!(grid.cols, 8);
        assert_eq!(grid.rows, 4);
        // Surviving content keeps its prefix, widened lines are padded.
        assert_eq!(line_text(&grid.rows()[0]), "hel     ");
        assert_eq!(line_text(&grid.rows()[1]), "wor     ");
        assert_eq!(line_text(&grid.rows()[2]), "        ");
    }

    #[test]
    fn clear_keeps_scrollback() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.write_str("aaaa\nbbbb\ncccc");
        let scrolled = grid.scrollback_len();
        assert!(scrolled > 0);
        grid.clear();
        assert!(grid.rows().iter().all(|l| l.iter().all(|c| c.ch == ' ')));
        assert_eq!(grid.scrollback_len(), scrolled);
    }

    #[test]
    fn put_char_after_fill_scrolls_and_wraps() {
        let mut grid = TerminalGrid::new(3, 2);
        // "abcdef" exactly fills 2 rows of 3.
        grid.write_str("abcdef");
        assert_eq!(grid.scrollback_len(), 0);
        grid.put_char('g');
        assert_eq!(grid.scrollback_len(), 1);
        assert_eq!(line_text(&grid.rows()[0]), "def");
        assert_eq!(line_text(&grid.rows()[1]), "g  ");
    }

    #[test]
    fn cr_is_ignored_for_layout() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.write_str("ab\r\ncd");
        assert_eq!(line_text(&grid.rows()[0]), "ab  ");
        assert_eq!(line_text(&grid.rows()[1]), "cd  ");
        assert_eq!(grid.scrollback_len(), 0);
    }

    #[test]
    fn carriage_return_resets_column() {
        let mut grid = TerminalGrid::new(6, 2);
        grid.write_str("abc");
        grid.carriage_return();
        grid.put_char('X');
        assert_eq!(line_text(&grid.rows()[0]), "Xbc   ");
    }

    #[test]
    fn backspace_moves_left_but_stops_at_column_zero() {
        let mut grid = TerminalGrid::new(6, 2);
        grid.write_str("abc");
        grid.backspace();
        grid.put_char('X');
        assert_eq!(line_text(&grid.rows()[0]), "abX   ");
        grid.carriage_return();
        grid.backspace();
        grid.put_char('Y');
        assert_eq!(line_text(&grid.rows()[0]), "YbX   ");
    }

    #[test]
    fn move_cursor_clamps_to_viewport() {
        let mut grid = TerminalGrid::new(6, 3);
        grid.write_str("ab\ncd\nef");
        // Cursor is on the last row, column 2.
        grid.move_cursor(-1, 0);
        grid.put_char('X');
        assert_eq!(line_text(&grid.rows()[1]), "cdX   ");
        // Up past the top edge stays on row 0.
        grid.move_cursor(-99, -99);
        grid.put_char('Y');
        assert_eq!(line_text(&grid.rows()[0]), "Yb    ");
        // Down/right past the edges clamps without wrapping.
        let mut grid = TerminalGrid::new(4, 2);
        grid.move_cursor(99, 99);
        grid.put_char('Z');
        assert_eq!(line_text(&grid.rows()[1]), "   Z");
        assert_eq!(grid.scrollback_len(), 0);
    }

    #[test]
    fn set_cursor_clamps_and_targets_a_cell() {
        let mut grid = TerminalGrid::new(5, 3);
        grid.set_cursor(1, 2);
        grid.put_char('A');
        assert_eq!(line_text(&grid.rows()[1]), "  A  ");
        // Out-of-range targets clamp to the last row/column.
        grid.set_cursor(99, 99);
        grid.put_char('B');
        assert_eq!(line_text(&grid.rows()[2]), "    B");
        assert_eq!(grid.scrollback_len(), 0);
    }

    #[test]
    fn erase_line_blanks_from_cursor() {
        let mut grid = TerminalGrid::new(6, 2);
        grid.write_str("abcdef");
        grid.set_cursor(0, 2);
        grid.erase_line_from_cursor(None);
        assert_eq!(line_text(&grid.rows()[0]), "ab    ");
        // A bounded erase only touches the requested cells.
        grid.set_cursor(0, 0);
        grid.write_str("abcdef");
        grid.set_cursor(0, 1);
        grid.erase_line_from_cursor(Some(2));
        assert_eq!(line_text(&grid.rows()[0]), "a  def");
    }

    #[test]
    fn cell_default_is_blank() {
        let cell = Cell::default();
        assert_eq!(cell.ch, ' ');
        assert_eq!(cell.fg, None);
        assert!(!cell.bold);
    }

    #[test]
    fn new_grid_is_blank() {
        let grid = TerminalGrid::new(3, 2);
        assert_eq!(grid_text(&grid), "   \n   ");
    }
}
