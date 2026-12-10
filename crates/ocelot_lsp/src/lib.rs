//! LSP client: JSON-RPC framing, transport, and client lifecycle.

pub mod client;
pub mod jsonrpc;
pub mod transport;

pub use client::{Client, ClientError, InitializeParams, InitializeResult};
pub use jsonrpc::{Message, Request, Response};
