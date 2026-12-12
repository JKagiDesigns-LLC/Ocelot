//! Debug Adapter Protocol client: framing and lifecycle for VS Code-style debugging.

pub mod client;
pub mod message;

pub use client::{DebugAdapterClient, DebugAdapterError, DebugMessage};
pub use message::{DebugEvent, DebugRequest, DebugResponse};
