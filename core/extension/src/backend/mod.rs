mod cli;
mod wasm;

pub use cli::*;
pub use wasm::*;

use crate::{
    ExtensionRequest, ExtensionResponse, MAX_PROTOCOL_BYTES, PanelEventOutput, PanelEventRequest,
    PanelEventResponse,
};

pub const EXECUTION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Debug, derive_more::Display)]
pub enum BackendError {
    #[display("extension request exceeds the 8 MiB protocol limit")]
    RequestTooLarge,
    #[display("extension response exceeds the 8 MiB protocol limit")]
    ResponseTooLarge,
    #[display("extension invocation timed out after 30 seconds")]
    Timeout,
    #[display("extension process failed: {_0}")]
    Process(String),
    #[display("extension WebAssembly failed: {_0}")]
    Wasm(String),
    #[display("extension returned malformed RON: {_0}")]
    MalformedResponse(String),
    #[display("failed to encode extension protocol RON: {_0}")]
    Protocol(String),
    #[display("extension reported an error: {_0}")]
    Extension(String),
}

impl std::error::Error for BackendError {}

pub trait ExtensionBackend: Send + Sync {
    fn invoke(&self, request: &ExtensionRequest) -> Result<crate::ExtensionOutputs, BackendError>;
    fn invoke_panel(&self, request: &PanelEventRequest) -> Result<PanelEventOutput, BackendError>;
}

pub(super) fn encode(request: &ExtensionRequest) -> Result<Vec<u8>, BackendError> {
    let bytes = ron::ser::to_string(request)
        .map_err(|error| BackendError::Protocol(error.to_string()))?
        .into_bytes();
    if bytes.len() > MAX_PROTOCOL_BYTES {
        Err(BackendError::RequestTooLarge)
    } else {
        Ok(bytes)
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<crate::ExtensionOutputs, BackendError> {
    if bytes.len() > MAX_PROTOCOL_BYTES {
        return Err(BackendError::ResponseTooLarge);
    }
    let response: ExtensionResponse = ron::de::from_bytes(bytes)
        .map_err(|error| BackendError::MalformedResponse(error.to_string()))?;
    response.map_err(BackendError::Extension)
}

pub(super) fn encode_panel(request: &PanelEventRequest) -> Result<Vec<u8>, BackendError> {
    let bytes = ron::ser::to_string(request)
        .map_err(|error| BackendError::Protocol(error.to_string()))?
        .into_bytes();
    if bytes.len() > MAX_PROTOCOL_BYTES {
        Err(BackendError::RequestTooLarge)
    } else {
        Ok(bytes)
    }
}

pub(super) fn decode_panel(bytes: &[u8]) -> Result<PanelEventOutput, BackendError> {
    if bytes.len() > MAX_PROTOCOL_BYTES {
        return Err(BackendError::ResponseTooLarge);
    }
    let response: PanelEventResponse = ron::de::from_bytes(bytes)
        .map_err(|error| BackendError::MalformedResponse(error.to_string()))?;
    response.map_err(BackendError::Extension)
}
