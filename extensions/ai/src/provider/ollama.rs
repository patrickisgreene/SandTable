use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

use super::{ProviderDelta, ProviderError, ProviderMessage, ProviderTool, ProviderTurn};

#[derive(Clone)]
pub struct OllamaProvider {
    client:   reqwest::Client,
    endpoint: String,
}

impl OllamaProvider {
    pub fn new(endpoint: impl Into<String>) -> Result<Self, ProviderError> {
        let endpoint = endpoint.into().trim_end_matches('/').to_owned();
        if !(endpoint.starts_with("http://") || endpoint.starts_with("https://")) {
            return Err(ProviderError::Request(
                "Ollama endpoint must use http or https".into(),
            ));
        }
        Ok(Self {
            client: reqwest::Client::new(),
            endpoint,
        })
    }

    pub async fn run_turn(
        &self,
        turn: ProviderTurn,
        output: mpsc::Sender<Result<ProviderDelta, ProviderError>>,
    ) -> Result<(), ProviderError> {
        let request = OllamaRequest {
            model:    turn.model.as_str(),
            messages: &turn.messages,
            tools:    turn.tools.iter().map(OllamaTool::from).collect(),
            stream:   true,
        };
        let response = self
            .client
            .post(format!("{}/api/chat", self.endpoint))
            .json(&request)
            .send()
            .await
            .map_err(|error| ProviderError::Request(error.to_string()))?
            .error_for_status()
            .map_err(|error| ProviderError::Request(error.to_string()))?;
        let mut bytes = response.bytes_stream();
        let mut pending = Vec::new();
        while let Some(chunk) = bytes.next().await {
            pending.extend_from_slice(
                &chunk.map_err(|error| ProviderError::Request(error.to_string()))?,
            );
            while let Some(newline) = pending.iter().position(|byte| *byte == b'\n') {
                let line: Vec<_> = pending.drain(..=newline).collect();
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                let item: OllamaResponse = serde_json::from_slice(&line)
                    .map_err(|error| ProviderError::Malformed(error.to_string()))?;
                if !item.message.content.is_empty()
                    && output
                        .send(Ok(ProviderDelta::Text(item.message.content)))
                        .await
                        .is_err()
                {
                    return Err(ProviderError::Cancelled);
                }
                for call in item.message.tool_calls {
                    if output
                        .send(Ok(ProviderDelta::ToolCall {
                            name:      call.function.name.into(),
                            arguments: call.function.arguments,
                        }))
                        .await
                        .is_err()
                    {
                        return Err(ProviderError::Cancelled);
                    }
                }
                if item.done {
                    let _ = output.send(Ok(ProviderDelta::Finished)).await;
                    return Ok(());
                }
            }
        }
        Err(ProviderError::Malformed(
            "stream ended without a completion frame".into(),
        ))
    }
}

#[derive(Serialize)]
struct OllamaRequest<'a> {
    model:    &'a str,
    messages: &'a [ProviderMessage],
    tools:    Vec<OllamaTool<'a>>,
    stream:   bool,
}

#[derive(Serialize)]
struct OllamaTool<'a> {
    r#type:   &'static str,
    function: OllamaFunction<'a>,
}

#[derive(Serialize)]
struct OllamaFunction<'a> {
    name:        &'a str,
    description: &'a str,
    parameters:  &'a Value,
}

impl<'a> From<&'a ProviderTool> for OllamaTool<'a> {
    fn from(tool: &'a ProviderTool) -> Self {
        Self {
            r#type:   "function",
            function: OllamaFunction {
                name:        tool.name.as_str(),
                description: &tool.description,
                parameters:  &tool.input_schema,
            },
        }
    }
}

#[derive(Deserialize)]
struct OllamaResponse {
    message: OllamaMessage,
    #[serde(default)]
    done:    bool,
}
#[derive(Deserialize)]
struct OllamaMessage {
    #[serde(default)]
    content:    String,
    #[serde(default)]
    tool_calls: Vec<OllamaToolCall>,
}
#[derive(Deserialize)]
struct OllamaToolCall {
    function: OllamaCalledFunction,
}
#[derive(Deserialize)]
struct OllamaCalledFunction {
    name:      String,
    arguments: Value,
}
