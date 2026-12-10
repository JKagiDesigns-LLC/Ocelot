//! Built-in AI assistant for Ocelot.
//!
//! Supports multiple providers (OpenAI-compatible, Anthropic, Ollama) behind a
//! single async interface. The UI crate will call into this layer for ghost
//! completions and chat panel responses.

pub mod provider;
pub mod types;

pub use provider::{AiError, AiProvider, AiProviderKind, AiRouter};
pub use types::{ChatMessage, ChatRole, CompletionRequest, CompletionResponse, FinishReason};
