mod ollama;

pub use ollama::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use smol_str::SmolStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTool {
    pub name:         SmolStr,
    pub description:  String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMessage {
    pub role:      SmolStr,
    pub content:   String,
    #[serde(default)]
    pub tool_name: Option<SmolStr>,
}

#[derive(Debug, Clone)]
pub struct ProviderTurn {
    pub model:    SmolStr,
    pub messages: Vec<ProviderMessage>,
    pub tools:    Vec<ProviderTool>,
}

#[derive(Debug, Clone)]
pub enum ProviderDelta {
    Text(String),
    ToolCall {
        name:      SmolStr,
        arguments: Value,
    },
    Finished,
}

#[derive(Debug, Clone, derive_more::Display)]
pub enum ProviderError {
    #[display("provider request failed: {_0}")]
    Request(String),
    #[display("provider returned malformed data: {_0}")]
    Malformed(String),
    #[display("provider session was cancelled")]
    Cancelled,
}

impl std::error::Error for ProviderError {}
