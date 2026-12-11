//! LSP client: JSON-RPC framing, transport, and client lifecycle.

pub mod client;
pub mod jsonrpc;
pub mod protocol;
pub mod server;
pub mod transport;

pub use client::{Client, ClientError, InitializeParams, InitializeResult};
pub use jsonrpc::{Message, Request, Response};
pub use server::{ServerCommand, ServerManager, ServerRegistry, ServerSession};
