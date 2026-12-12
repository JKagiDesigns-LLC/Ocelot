//! egui panel that renders the terminal grid and forwards keyboard input to the
//! PTY worker.
//!
//! The panel is a thin shell: [`crate::pty_worker`] owns the shell process and
//! pumps its bytes, [`ocelot_core::terminal::TerminalGrid`] owns the screen, and
//! the VTE parser here translates the shell's escape sequences into grid calls.
//! Only a deliberately small subset of VT is implemented — no scrolling regions,
//! no alternate screen, no OSC.

use ocelot_core::terminal::{Cell, TerminalGrid};

use crate::pty_worker::{PtyEvent, PtyWorker};

/// Columns of a freshly created (not yet sized) grid.
const DEFAULT_COLS: u16 = 80;
/// Rows of a freshly created (not yet sized) grid.
const DEFAULT_ROWS: u16 = 24;
/// Height of the scroll area the grid is rendered into.
const VIEW_HEIGHT: f32 = 180.0;
/// Upper bound on bytes fed to the parser for one [`TerminalPanel::pump`] call.
const MAX_PUMP_BYTES: usize = 256 * 1024;

/// Default foreground index used by SGR 30-37.
const ANSI_COLORS: [(u8, u8, u8); 8] = [
    (0x1b, 0x1b, 0x1b),
    (0xcd, 0x31, 0x31),
    (0x0d, 0xbc, 0x79),
    (0xe5, 0xe5, 0x10),
    (0x24, 0x72, 0xc8),
    (0xbc, 0x3f, 0xbc),
    (0x11, 0xa8, 0xcd),
    (0xe5, 0xe5, 0xe5),
];

/// Integrated terminal: PTY worker + VTE parser + screen grid.
pub struct TerminalPanel {
    grid: TerminalGrid,
    parser: vte::Parser,
    worker: Option<PtyWorker>,
    /// Unused draft buffer kept in the public shape of the panel.
    #[allow(dead_code)]
    input: String,
    open: bool,
}

impl Default for TerminalPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalPanel {
    /// Creates a closed panel with an empty 80x24 grid and no running shell.
    pub fn new() -> Self {
        Self {
            grid: TerminalGrid::new(DEFAULT_COLS as usize, DEFAULT_ROWS as usize),
            parser: vte::Parser::new(),
            worker: None,
            input: String::new(),
            open: false,
        }
    }

    /// Whether the panel is currently shown (and the shell running).
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens or closes the panel, spawning/stopping the shell on transitions.
    ///
    /// `cols`/`rows` are the initial pty size; resizes afterwards go through the
    /// worker's `resize`.
    pub fn set_open(&mut self, open: bool, cols: u16, rows: u16) {
        if open == self.open {
            return;
        }
        self.open = open;
        if open {
            // First open (or reopen after an exit) starts a fresh shell.
            if self.worker.is_none() {
                match PtyWorker::spawn(cols, rows) {
                    Ok(worker) => {
                        self.grid.resize(cols as usize, rows as usize);
                        self.worker = Some(worker);
                    }
                    Err(e) => {
                        eprintln!("pty spawn failed: {e}");
                        self.worker = None;
                    }
                }
            }
        } else if let Some(worker) = self.worker.take() {
            worker.shutdown();
        }
    }

    /// Drains pending shell output and feeds it through the VTE parser.
    ///
    /// Called once per frame; does at most one pass over the worker's events so
    /// the UI thread never blocks on the shell.
    pub fn pump(&mut self) {
        let Some(worker) = self.worker.as_mut() else {
            return;
        };
        let mut budget = MAX_PUMP_BYTES;
        for event in worker.poll_events() {
            match event {
                PtyEvent::Output(bytes) => {
                    if bytes.len() > budget {
                        budget = 0;
                        continue;
                    }
                    budget -= bytes.len();
                    self.feed(&bytes);
                }
                PtyEvent::Exited(_) | PtyEvent::Error(_) => {}
            }
        }
    }

    /// Type `text` into the shell.
    ///
    /// Used to run a startup command (for example `cd` into the workspace) without the user
    /// having to type it, and by the key handler for everything the user does type.
    pub fn write_str(&mut self, text: &str) {
        if let Some(worker) = self.worker.as_ref() {
            worker.write(text.as_bytes());
        }
    }

    /// Runs `bytes` through the parser, updating the grid via [`Performer`].
    fn feed(&mut self, bytes: &[u8]) {
        let mut performer = Performer {
            grid: &mut self.grid,
            bold: false,
            fg: None,
        };
        for &byte in bytes {
            self.parser.advance(&mut performer, byte);
        }
    }

    /// The visible grid rendered as plain text, one line per row.
    ///
    /// Exists so tests (and the pty smoke check) can assert on what the terminal actually
    /// shows without going through egui.
    pub fn snapshot_text(&self) -> String {
        self.grid
            .rows()
            .iter()
            .map(|row| row.iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Whether the visible grid contains `needle`.
    pub fn contains_text(&self, needle: &str) -> bool {
        self.snapshot_text().contains(needle)
    }

    /// Renders the terminal grid and forwards keyboard input.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        if !self.open {
            return;
        }
        let mut text = String::new();
        for (i, line) in self.grid.rows().iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            text.extend(line.iter().map(|cell: &Cell| cell.ch));
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .max_height(VIEW_HEIGHT)
            .show(ui, |ui| {
                ui.monospace(text);
            });

        let events = ui.input(|i| i.events.clone());
        let mut payload = Vec::new();
        for event in events {
            match event {
                egui::Event::Text(t) => payload.extend_from_slice(t.as_bytes()),
                egui::Event::Paste(t) => payload.extend_from_slice(t.as_bytes()),
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if modifiers.command {
                        continue;
                    }
                    match key {
                        egui::Key::Enter => payload.push(b'\r'),
                        egui::Key::Backspace => payload.push(0x7f),
                        egui::Key::Tab => payload.push(b'\t'),
                        egui::Key::Escape => payload.push(0x1b),
                        egui::Key::ArrowUp => payload.extend_from_slice(b"\x1b[A"),
                        egui::Key::ArrowDown => payload.extend_from_slice(b"\x1b[B"),
                        egui::Key::ArrowRight => payload.extend_from_slice(b"\x1b[C"),
                        egui::Key::ArrowLeft => payload.extend_from_slice(b"\x1b[D"),
                        egui::Key::Home => payload.extend_from_slice(b"\x1b[H"),
                        egui::Key::End => payload.extend_from_slice(b"\x1b[F"),
                        egui::Key::Delete => payload.extend_from_slice(b"\x1b[3~"),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if !payload.is_empty() {
            if let Some(worker) = self.worker.as_ref() {
                worker.write(&payload);
            }
        }
    }
}

/// Minimal [`vte::Perform`] implementation mapping the escape sequences a shell
/// actually emits onto [`TerminalGrid`] calls.
struct Performer<'a> {
    grid: &'a mut TerminalGrid,
    /// Whether SGR bold is currently active.
    bold: bool,
    /// Colour applied to subsequently printed cells.
    fg: Option<(u8, u8, u8)>,
}

impl Performer<'_> {
    /// The active SGR default-parameter value at `index` (`None` means "1"/"0").
    fn param(params: &vte::Params, index: usize) -> u16 {
        params
            .iter()
            .nth(index)
            .and_then(|sub| sub.first().copied())
            .unwrap_or(0)
    }
}

impl vte::Perform for Performer<'_> {
    fn print(&mut self, c: char) {
        self.grid.put_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x0a..=0x0c => self.grid.write_str("\n"),
            0x0d => self.grid.carriage_return(),
            0x08 => self.grid.backspace(),
            0x09 => {
                // Tab: advance to the next multiple of 8 columns.
                let col = self.grid.cursor_col() % 8;
                self.grid.move_cursor(0, (8 - col) as i32);
            }
            _ => {}
        }
    }

    fn csi_dispatch(
        &mut self,
        params: &vte::Params,
        intermediates: &[u8],
        _ignore: bool,
        action: char,
    ) {
        if !intermediates.is_empty() {
            return;
        }
        match action {
            'A' => self
                .grid
                .move_cursor(-(Self::param(params, 0).max(1) as i32), 0),
            'B' => self
                .grid
                .move_cursor(Self::param(params, 0).max(1) as i32, 0),
            'C' => self
                .grid
                .move_cursor(0, Self::param(params, 0).max(1) as i32),
            'D' => self
                .grid
                .move_cursor(0, -(Self::param(params, 0).max(1) as i32)),
            'H' | 'f' => {
                let row = Self::param(params, 0).max(1) as usize;
                let col = Self::param(params, 1).max(1) as usize;
                self.grid.set_cursor(row - 1, col - 1);
            }
            'J' => {
                // Only "erase whole display" is supported.
                if matches!(Self::param(params, 0), 2 | 3) {
                    self.grid.clear();
                }
            }
            'K' => match Self::param(params, 0) {
                1 => {}
                2 => {
                    self.grid.carriage_return();
                    self.grid.erase_line_from_cursor(None);
                }
                _ => self.grid.erase_line_from_cursor(None),
            },
            'm' => self.sgr(params),
            _ => {}
        }
    }

    /// No-ops: OSC (window titles, clipboard) and ESC sequences are not emulated.
    fn osc_dispatch(&mut self, _params: &[&[u8]], _bell_terminated: bool) {}

    fn esc_dispatch(&mut self, _intermediates: &[u8], _ignore: bool, _byte: u8) {}
}

impl Performer<'_> {
    /// Applies an SGR (`CSI m`) sequence: bold, reset and the 8-colour ranges.
    fn sgr(&mut self, params: &vte::Params) {
        for sub in params.iter() {
            let Some(&code) = sub.first() else { continue };
            match code {
                0 => {
                    self.bold = false;
                    self.fg = None;
                }
                1 => self.bold = true,
                22 => self.bold = false,
                30..=37 => self.fg = Some(ANSI_COLORS[(code - 30) as usize]),
                39 => self.fg = None,
                90..=97 => self.fg = Some(ANSI_COLORS[(code - 90) as usize]),
                // Background colours are accepted but not rendered yet.
                40..=47 | 100..=107 => {}
                _ => {}
            }
        }
    }
}
