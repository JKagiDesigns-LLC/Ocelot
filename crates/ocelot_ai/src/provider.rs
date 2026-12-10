//! AI provider abstraction and concrete implementations.
//!
//! Providers supported:
//! - OpenAI-compatible (chat completions endpoint)
//! - Anthropic (messages API)
//! - Ollama (local /generate endpoint)

use crate::types::{
    ChatMessage, CompletionRequest, CompletionResponse, FinishReason, ResponseType,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Errors that can occur when calling an AI provider.
#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("provider returned non-success status {status}: {body}")]
    Provider { status: u16, body: String },
    #[error("failed to parse provider response: {0}")]
    Parse(String),
    #[error("missing api key")]
    MissingApiKey,
    #[error("unsupported response type")]
    UnsupportedResponseType,
}

/// Identifies a supported provider kind.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum AiProviderKind {
    #[default]
    OpenAiCompatible,
    Anthropic,
    Ollama,
}

/// Abstraction over a single AI provider.
#[async_trait]
pub trait AiProvider: Send + Sync {
    /// Request a chat completion.
    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse, AiError>;
}

/// Configuration for an OpenAI-compatible provider.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenAiConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

impl OpenAiConfig {
    /// Default to the public OpenAI API.
    pub fn openai(api_key: impl Into<String>) -> Self {
        Self {
            base_url: "https://api.openai.com/v1".to_string(),
            api_key: Some(api_key.into()),
            model: "gpt-4o-mini".to_string(),
        }
    }

    /// Local endpoint (Ollama, LM Studio, etc.) with no API key.
    pub fn local(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            api_key: None,
            model: model.into(),
        }
    }
}

/// OpenAI-compatible provider implementation.
#[derive(Clone, Debug)]
pub struct OpenAiProvider {
    client: reqwest::Client,
    config: OpenAiConfig,
}

impl OpenAiProvider {
    pub fn new(config: OpenAiConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            config,
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
struct OpenAiMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct OpenAiRequestBody {
    model: String,
    messages: Vec<OpenAiMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    stream: bool,
}

#[derive(Deserialize, Debug)]
struct OpenAiChoice {
    message: OpenAiMessage,
    finish_reason: Option<String>,
}

#[derive(Deserialize, Debug)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
    #[serde(default)]
    usage: serde_json::Value,
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse, AiError> {
        if request.response_type != ResponseType::NonStreaming {
            return Err(AiError::UnsupportedResponseType);
        }
        let mut req = self
            .client
            .post(format!("{}/chat/completions", self.config.base_url))
            .header("Content-Type", "application/json");
        if let Some(key) = &self.config.api_key {
            req = req.header("Authorization", format!("Bearer {key}"));
        }
        let body = OpenAiRequestBody {
            model: self.config.model.clone(),
            messages: request
                .messages
                .into_iter()
                .map(|m| OpenAiMessage {
                    role: match m.role {
                        crate::types::ChatRole::System => "system".to_string(),
                        crate::types::ChatRole::User => "user".to_string(),
                        crate::types::ChatRole::Assistant => "assistant".to_string(),
                    },
                    content: m.content,
                })
                .collect(),
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream: false,
        };
        let response = req.json(&body).send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(AiError::Provider {
                status: status.as_u16(),
                body,
            });
        }
        let data: OpenAiResponse = response.json().await?;
        let choice = data
            .choices
            .first()
            .ok_or_else(|| AiError::Parse("no choices returned".to_string()))?;
        let finish_reason = match choice.finish_reason.as_deref() {
            Some("stop") => FinishReason::Stop,
            Some("length") => FinishReason::Length,
            _ => FinishReason::Other,
        };
        Ok(CompletionResponse {
            text: choice.message.content.clone(),
            finish_reason,
            metadata: serde_json::json!({"usage": data.usage}),
        })
    }
}

/// Configuration for Anthropic.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnthropicConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub version: String,
}

impl AnthropicConfig {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            base_url: "https://api.anthropic.com".to_string(),
            api_key: api_key.into(),
            model: "claude-3-5-haiku-20241022".to_string(),
            version: "2023-06-01".to_string(),
        }
    }
}

/// Anthropic provider implementation.
#[derive(Clone, Debug)]
pub struct AnthropicProvider {
    client: reqwest::Client,
    config: AnthropicConfig,
}

impl AnthropicProvider {
    pub fn new(config: AnthropicConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            config,
        }
    }
}

#[derive(Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct AnthropicRequestBody {
    model: String,
    messages: Vec<AnthropicMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

#[derive(Deserialize, Debug)]
struct AnthropicContent {
    text: String,
}

#[derive(Deserialize, Debug)]
struct AnthropicResponse {
    content: Vec<AnthropicContent>,
    #[serde(default)]
    usage: serde_json::Value,
    stop_reason: Option<String>,
}

#[async_trait]
impl AiProvider for AnthropicProvider {
    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse, AiError> {
        if request.response_type != ResponseType::NonStreaming {
            return Err(AiError::UnsupportedResponseType);
        }
        let (system, messages): (Option<String>, Vec<ChatMessage>) = {
            let system = request
                .messages
                .iter()
                .find(|m| matches!(m.role, crate::types::ChatRole::System))
                .map(|m| m.content.clone());
            let messages: Vec<ChatMessage> = request
                .messages
                .into_iter()
                .filter(|m| !matches!(m.role, crate::types::ChatRole::System))
                .collect();
            (system, messages)
        };
        let body = AnthropicRequestBody {
            model: self.config.model.clone(),
            messages: messages
                .into_iter()
                .map(|m| AnthropicMessage {
                    role: match m.role {
                        crate::types::ChatRole::User => "user".to_string(),
                        _ => "assistant".to_string(),
                    },
                    content: m.content,
                })
                .collect(),
            max_tokens: request.max_tokens.or(Some(4096)),
            temperature: request.temperature,
        };
        let mut req = self
            .client
            .post(format!("{}/v1/messages", self.config.base_url))
            .header("Content-Type", "application/json")
            .header("x-api-key", &self.config.api_key)
            .header("anthropic-version", &self.config.version);
        if let Some(sys) = system {
            req = req.json(&serde_json::json!({"system": sys}));
        }
        let response = req.json(&body).send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(AiError::Provider {
                status: status.as_u16(),
                body,
            });
        }
        let data: AnthropicResponse = response.json().await?;
        let text = data
            .content
            .into_iter()
            .map(|c| c.text)
            .collect::<Vec<_>>()
            .join("");
        let finish_reason = match data.stop_reason.as_deref() {
            Some("end_turn") => FinishReason::Stop,
            Some("max_tokens") => FinishReason::Length,
            _ => FinishReason::Other,
        };
        Ok(CompletionResponse {
            text,
            finish_reason,
            metadata: serde_json::json!({"usage": data.usage}),
        })
    }
}

/// Configuration for a local Ollama server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OllamaConfig {
    pub base_url: String,
    pub model: String,
}

impl OllamaConfig {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            model: model.into(),
        }
    }
}

/// Ollama provider implementation.
#[derive(Clone, Debug)]
pub struct OllamaProvider {
    client: reqwest::Client,
    config: OllamaConfig,
}

impl OllamaProvider {
    pub fn new(config: OllamaConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            config,
        }
    }
}

#[derive(Serialize)]
struct OllamaRequestBody {
    model: String,
    messages: Vec<OllamaMessage>,
    stream: bool,
}

#[derive(Serialize, Deserialize, Debug)]
struct OllamaMessage {
    role: String,
    content: String,
}

#[derive(Deserialize, Debug)]
struct OllamaResponse {
    message: OllamaMessage,
    #[serde(default)]
    done: bool,
}

#[async_trait]
impl AiProvider for OllamaProvider {
    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse, AiError> {
        if request.response_type != ResponseType::NonStreaming {
            return Err(AiError::UnsupportedResponseType);
        }
        let body = OllamaRequestBody {
            model: self.config.model.clone(),
            messages: request
                .messages
                .into_iter()
                .map(|m| OllamaMessage {
                    role: match m.role {
                        crate::types::ChatRole::System => "system".to_string(),
                        crate::types::ChatRole::User => "user".to_string(),
                        crate::types::ChatRole::Assistant => "assistant".to_string(),
                    },
                    content: m.content,
                })
                .collect(),
            stream: false,
        };
        let response = self
            .client
            .post(format!("{}/api/chat", self.config.base_url))
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(AiError::Provider {
                status: status.as_u16(),
                body,
            });
        }
        let data: OllamaResponse = response.json().await?;
        Ok(CompletionResponse {
            text: data.message.content,
            finish_reason: if data.done {
                FinishReason::Stop
            } else {
                FinishReason::Other
            },
            metadata: serde_json::Value::Null,
        })
    }
}

/// A router that selects a provider by kind.
#[derive(Default)]
pub struct AiRouter {
    providers: std::collections::HashMap<AiProviderKind, Box<dyn AiProvider + Send + Sync>>,
}

impl Clone for AiRouter {
    fn clone(&self) -> Self {
        Self {
            providers: std::collections::HashMap::new(),
        }
    }
}

impl std::fmt::Debug for AiRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiRouter")
            .field("providers", &self.providers.len())
            .finish()
    }
}

impl AiRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, kind: AiProviderKind, provider: Box<dyn AiProvider + Send + Sync>) {
        self.providers.insert(kind, provider);
    }

    pub async fn complete(
        &self,
        kind: AiProviderKind,
        request: CompletionRequest,
    ) -> Result<CompletionResponse, AiError> {
        let provider = self
            .providers
            .get(&kind)
            .ok_or_else(|| AiError::Parse(format!("provider {kind:?} not registered")))?;
        provider.complete(request).await
    }

    /// Number of registered providers.
    pub fn len(&self) -> usize {
        self.providers.len()
    }

    /// Whether no providers are registered.
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_config_default_url() {
        let cfg = OpenAiConfig::openai("sk-test");
        assert_eq!(cfg.base_url, "https://api.openai.com/v1");
        assert_eq!(cfg.model, "gpt-4o-mini");
    }

    #[test]
    fn completion_request_prompt_builds_messages() {
        let req = CompletionRequest::prompt(Some("be helpful".to_string()), "hello");
        assert_eq!(req.messages.len(), 2);
        assert_eq!(req.messages[0].role, crate::types::ChatRole::System);
        assert_eq!(req.messages[1].role, crate::types::ChatRole::User);
    }
}
