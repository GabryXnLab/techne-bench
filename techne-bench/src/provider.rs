//! Il provider visto dal banco: una chiamata di chat in formato OpenAI-compatibile (D39), sincrona.
//! Il client HTTP vero vive nel binario; il crate resta senza I/O e i test usano un provider registrato.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub cache_hit_tokens: u32,
}

impl std::ops::AddAssign for Usage {
    fn add_assign(&mut self, o: Usage) {
        self.prompt_tokens += o.prompt_tokens;
        self.completion_tokens += o.completion_tokens;
        self.cache_hit_tokens += o.cache_hit_tokens;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCallRequest {
    /// Id del provider, da rimandare nel messaggio `tool`.
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum ChatMessage {
    System { content: String },
    User { content: String },
    Assistant { content: String, #[serde(default)] tool_calls: Vec<ToolCallRequest> },
    Tool { tool_call_id: String, content: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    /// Strumenti nativi: `{name, description, parameters}` (JSON Schema), già nell'ordine deterministico.
    pub tools: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatResponse {
    pub content: String,
    pub tool_calls: Vec<ToolCallRequest>,
    pub usage: Usage,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProviderError {
    #[error("chiave mancante per {0}")]
    MissingKey(String),
    #[error("provider: {0}")]
    Http(String),
    /// Risposta registrata finita (replay): il compito ha chiesto più giri di quelli registrati.
    #[error("replay esaurito")]
    Exhausted,
}

pub trait LlmProvider: Send + Sync {
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError>;
}
