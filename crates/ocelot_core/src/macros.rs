//! Vim-style macro recording for Ocelot.
//!
//! Records key chords into named registers and replays them later.

use crate::KeyChord;
use std::collections::HashMap;

/// A recorded macro: a sequence of key chords.
#[derive(Clone, Debug, Default)]
pub struct Macro {
    pub chords: Vec<KeyChord>,
}

/// Vim-style macro recorder with 26 named registers.
#[derive(Clone, Debug, Default)]
pub struct MacroRecorder {
    registers: HashMap<char, Macro>,
    current: Vec<KeyChord>,
    recording: Option<char>,
}

impl MacroRecorder {
    /// Create an empty recorder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Start recording into `register`. Returns the previous contents, if any.
    pub fn start(&mut self, register: char) -> Option<Macro> {
        let register = register.to_ascii_lowercase();
        self.recording = Some(register);
        self.current.clear();
        self.registers.remove(&register)
    }

    /// Stop recording and save the current macro to the active register.
    pub fn stop(&mut self) -> Option<char> {
        let register = self.recording.take()?;
        let chords = std::mem::take(&mut self.current);
        self.registers.insert(register, Macro { chords });
        Some(register)
    }

    /// Returns true if currently recording.
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Returns the active register, if recording.
    pub fn active_register(&self) -> Option<char> {
        self.recording
    }

    /// Record a chord while recording.
    pub fn record(&mut self, chord: KeyChord) {
        if self.recording.is_some() {
            self.current.push(chord);
        }
    }

    /// Return a copy of the macro stored in `register`, if any.
    pub fn get(&self, register: char) -> Option<&Macro> {
        self.registers.get(&register.to_ascii_lowercase())
    }

    /// Return the chords for `register`, if any.
    pub fn chords(&self, register: char) -> Option<&[KeyChord]> {
        self.get(register).map(|m| m.chords.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::KeyChord;

    #[test]
    fn records_and_replays_single_register() {
        let mut m = MacroRecorder::new();
        m.start('a');
        m.record(KeyChord::plain('i'));
        m.record(KeyChord::plain('h'));
        m.stop();
        assert_eq!(m.chords('a').unwrap().len(), 2);
        assert!(!m.is_recording());
    }

    #[test]
    fn starting_overwrites_register() {
        let mut m = MacroRecorder::new();
        m.start('a');
        m.record(KeyChord::plain('x'));
        m.stop();
        m.start('a');
        m.record(KeyChord::plain('y'));
        m.stop();
        assert_eq!(m.chords('a').unwrap().len(), 1);
    }

    #[test]
    fn ignores_record_when_not_recording() {
        let mut m = MacroRecorder::new();
        m.record(KeyChord::plain('x'));
        assert!(m.get('x').is_none());
    }
}
