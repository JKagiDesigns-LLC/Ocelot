//! LSP client: JSON-RPC framing, transport, and client lifecycle.

pub mod jsonrpc;
pub mod transport;

pub use jsonrpc::{Message, Request, Response};
