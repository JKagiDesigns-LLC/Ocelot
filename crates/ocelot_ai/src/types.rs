//! AI provider request/response types.

use serde::{Deserialize, Serialize};

/// Role of a chat participant.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    System,
    User,
    Assistant,
}

/// One message in a chat completion request.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::System,
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::User,
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::Assistant,
            content: content.into(),
        }
    }
}

/// Why a completion stopped generating tokens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FinishReason {
    /// Reached a natural stopping point.
    #[default]
    Stop,
    /// Hit the maximum token limit.
    Length,
    /// Provider-specific or unknown reason.
    Other,
}

/// Whether to stream the completion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResponseType {
    /// Return a single complete response.
    #[default]
    NonStreaming,
    /// Yield tokens as they are generated (future work).
    Streaming,
}

/// Request to an AI provider.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompletionRequest {
    pub messages: Vec<ChatMessage>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub response_type: ResponseType,
}

impl CompletionRequest {
    pub fn new(messages: Vec<ChatMessage>) -> Self {
        Self {
            messages,
            max_tokens: None,
            temperature: Some(0.2),
            response_type: ResponseType::NonStreaming,
        }
    }

    pub fn prompt(system: impl Into<Option<String>>, user: impl Into<String>) -> Self {
        let mut messages = Vec::new();
        if let Some(sys) = system.into() {
            messages.push(ChatMessage::system(sys));
        }
        messages.push(ChatMessage::user(user.into()));
        Self {
            messages,
            max_tokens: None,
            temperature: Some(0.2),
            response_type: ResponseType::NonStreaming,
        }
    }
}

/// A single completion response.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompletionResponse {
    pub text: String,
    pub finish_reason: FinishReason,
    pub metadata: serde_json::Value,
}

impl CompletionResponse {
    pub fn from_text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            finish_reason: FinishReason::Stop,
            metadata: serde_json::Value::Null,
        }
    }
}
