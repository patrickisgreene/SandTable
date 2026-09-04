use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smol_str::SmolStr;
use snd_file::ai::CapabilityGroup;

use crate::{ProviderTool, RiskClass};

#[derive(Debug, Clone)]
pub struct ToolDefinition {
    pub name:        &'static str,
    pub description: &'static str,
    pub capability:  CapabilityGroup,
    pub risk:        RiskClass,
    pub schema:      Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TargetVersion {
    pub target:  String,
    pub version: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub name:          SmolStr,
    pub arguments:     Value,
    pub preconditions: Vec<TargetVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub content:            Value,
    pub resulting_versions: Vec<TargetVersion>,
}

#[derive(bevy::prelude::Resource, Default)]
pub struct ToolRegistry(pub Vec<ToolDefinition>);

impl ToolRegistry {
    pub fn built_in() -> Self {
        use CapabilityGroup::*;
        Self(vec![
            ToolDefinition {
                name:        "workspace.read",
                description: "Read workspace metadata and load/dirty state",
                capability:  DocumentRead,
                risk:        RiskClass::Normal,
                schema:      json!({"type":"object","properties":{},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "graphs.list",
                description: "List graphs and their current target versions",
                capability:  DocumentRead,
                risk:        RiskClass::Normal,
                schema:      json!({"type":"object","properties":{},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "editor.context",
                description: "Read active graph and semantic editor context",
                capability:  EditorContext,
                risk:        RiskClass::Normal,
                schema:      json!({"type":"object","properties":{},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "diagnostics.read",
                description: "Read curated application diagnostics",
                capability:  Diagnostics,
                risk:        RiskClass::Normal,
                schema:      json!({"type":"object","properties":{},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "graph.delete",
                description: "Delete an authored graph target",
                capability:  GraphEdit,
                risk:        RiskClass::Destructive,
                schema:      json!({"type":"object","required":["graph_id","version"],"properties":{"graph_id":{"type":"string","format":"uuid"},"version":{"type":"integer","minimum":0}},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "execution.run",
                description: "Run a graph target",
                capability:  Execution,
                risk:        RiskClass::ExternalExecution,
                schema:      json!({"type":"object","required":["graph_id","version"],"properties":{"graph_id":{"type":"string","format":"uuid"},"version":{"type":"integer","minimum":0}},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "execution.cancel",
                description: "Cancel the active execution",
                capability:  Execution,
                risk:        RiskClass::Normal,
                schema:      json!({"type":"object","properties":{},"additionalProperties":false}),
            },
            ToolDefinition {
                name:        "revision.restore",
                description: "Create compensating operations restoring a revision",
                capability:  Revisions,
                risk:        RiskClass::RevisionRestore,
                schema:      json!({"type":"object","required":["target","revision"],"properties":{"target":{"type":"string"},"revision":{"type":"integer"}},"additionalProperties":false}),
            },
        ])
    }

    pub fn provider_tools(&self) -> Vec<ProviderTool> {
        self.0
            .iter()
            .map(|tool| ProviderTool {
                name:         tool.name.into(),
                description:  tool.description.into(),
                input_schema: tool.schema.clone(),
            })
            .collect()
    }
}
