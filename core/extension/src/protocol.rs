use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_file::{RawValue, graph::GraphId};
use snd_graph::{ExtensionId, PropertyBag};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum InvocationMode {
    Runtime,
    Compile,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionRequest {
    pub extension_id: ExtensionId,
    pub node_type:    SmolStr,
    pub properties:   PropertyBag,
    pub inputs:       BTreeMap<SmolStr, RawValue>,
    pub mode:         InvocationMode,
}
pub type ExtensionOutputs = BTreeMap<SmolStr, RawValue>;
pub type ExtensionResponse = Result<ExtensionOutputs, String>;

/// Additive API-1 message used only by extensions that declare a panel. Node execution keeps its
/// original wire shape; a panel-capable backend distinguishes this structure by its `panel_event`
/// field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelEventRequest {
    pub panel_event:  PanelEvent,
    pub extension_id: ExtensionId,
    pub graph_type:   SmolStr,
    pub graph_id:     GraphId,
    pub widget_id:    SmolStr,
    pub form:         BTreeMap<SmolStr, RawValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PanelEvent {
    Commit { value: RawValue },
    Click,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PanelEventOutput {
    #[serde(default)]
    pub bindings: BTreeMap<SmolStr, RawValue>,
}

pub type PanelEventResponse = Result<PanelEventOutput, String>;

/// Newline-delimited RON protocol used by persistent CLI AI-provider sessions. Unlike ordinary
/// node invocations, one child remains alive until `Shutdown` or a session failure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AiProviderHostFrame {
    Initialize {
        session_id:    uuid::Uuid,
        configuration: BTreeMap<SmolStr, RawValue>,
        /// Resolved only in memory immediately before the frame is sent.
        credentials:   BTreeMap<SmolStr, String>,
    },
    Turn {
        turn_id:       uuid::Uuid,
        model:         SmolStr,
        messages_json: String,
        tools_json:    String,
    },
    ToolResult {
        turn_id:     uuid::Uuid,
        call_id:     SmolStr,
        result_json: String,
    },
    Cancel {
        turn_id: uuid::Uuid,
    },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AiProviderChildFrame {
    Ready,
    TextDelta {
        turn_id: uuid::Uuid,
        text:    String,
    },
    ToolCallDelta {
        turn_id:        uuid::Uuid,
        call_id:        SmolStr,
        name:           SmolStr,
        arguments_json: String,
    },
    TurnFinished {
        turn_id: uuid::Uuid,
    },
    Error {
        turn_id: Option<uuid::Uuid>,
        code:    SmolStr,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolScopeFrame {
    Selection,
    ViewedGraph,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphToolRequest {
    pub extension_id:   ExtensionId,
    pub tool_id:        SmolStr,
    pub graph_id:       GraphId,
    pub graph_type:     SmolStr,
    pub graph_snapshot: String,
    pub selected:       Vec<snd_file::GraphNodeId>,
    pub scope:          ToolScopeFrame,
    pub options:        BTreeMap<SmolStr, RawValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GraphToolEffect {
    GraphEdits(String),
    ReplaceSelection(Vec<snd_file::GraphNodeId>),
    SetCollapsed {
        nodes:     Vec<snd_file::GraphNodeId>,
        collapsed: bool,
    },
    FrameNodes(Vec<snd_file::GraphNodeId>),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GraphToolResult {
    pub effects: Vec<GraphToolEffect>,
}
pub type GraphToolResponse = Result<GraphToolResult, String>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_round_trips_through_ron() {
        let response: ExtensionResponse = Ok(BTreeMap::from([(
            "value".into(),
            RawValue::from_string("hello"),
        )]));
        let encoded = ron::ser::to_string(&response).unwrap();
        let decoded: ExtensionResponse = ron::de::from_str(&encoded).unwrap();
        assert_eq!(decoded, response);
    }

    #[test]
    fn panel_response_round_trips_through_ron() {
        let response: PanelEventResponse = Ok(PanelEventOutput {
            bindings: BTreeMap::from([("compile_result".into(), RawValue::from_string("ready"))]),
        });
        let encoded = ron::ser::to_string(&response).unwrap();
        assert_eq!(
            ron::de::from_str::<PanelEventResponse>(&encoded).unwrap(),
            response
        );
    }
}
