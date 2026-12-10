//! Core editor engine: text buffer, coordinates, and change primitives.

pub mod buffer;

pub use buffer::{Buffer, Position, Range, TextEdit};
