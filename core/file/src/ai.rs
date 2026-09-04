//! Durable, non-secret AI workspace state.
//!
//! Provider credentials and live bearer tokens intentionally do not appear in these types. They
//! are resolved from the operating-system credential store by `snd_ai` using `CredentialId`.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use uuid::Uuid;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Debug,
            Clone,
            Copy,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            Serialize,
            Deserialize
        )]
        pub struct $name(pub Uuid);

        impl $name {
            pub fn new() -> Self { Self(Uuid::new_v4()) }
        }

        impl Default for $name {
            fn default() -> Self { Self::new() }
        }
    };
}

id_type!(AgentId);
id_type!(ProviderProfileId);
id_type!(ConversationId);
id_type!(PairingId);
id_type!(ActorId);
id_type!(ActionId);
id_type!(SessionId);
id_type!(CredentialId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AiActionContext {
    pub actor:   ActorId,
    pub action:  ActionId,
    pub session: SessionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderKind {
    Ollama,
    Anthropic,
    Extension { extension_id: SmolStr },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProviderProfile {
    pub id:         ProviderProfileId,
    pub label:      SmolStr,
    pub kind:       ProviderKind,
    pub endpoint:   Option<SmolStr>,
    pub credential: Option<CredentialId>,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize
)]
pub enum CapabilityGroup {
    DocumentRead,
    EditorContext,
    Diagnostics,
    GraphEdit,
    ProfileThemeEdit,
    Execution,
    Revisions,
    SensitiveData,
    PresentationCapture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolRule {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PermissionPolicy {
    pub capabilities:   BTreeSet<CapabilityGroup>,
    pub tool_overrides: BTreeMap<SmolStr, ToolRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentLimits {
    pub max_tool_calls_per_turn:  u32,
    pub provider_timeout_seconds: u32,
    pub tool_timeout_seconds:     u32,
}

impl Default for AgentLimits {
    fn default() -> Self {
        Self {
            max_tool_calls_per_turn:  32,
            provider_timeout_seconds: 120,
            tool_timeout_seconds:     30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentProfile {
    pub id:            AgentId,
    pub display_name:  SmolStr,
    pub provider:      ProviderProfileId,
    pub model:         SmolStr,
    pub system_prompt: String,
    pub limits:        AgentLimits,
    pub permissions:   PermissionPolicy,
    pub conversation:  ConversationId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConversationRole {
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConversationMessage {
    pub id:         Uuid,
    pub role:       ConversationRole,
    pub content:    String,
    pub tool_name:  Option<SmolStr>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Conversation {
    pub id:       ConversationId,
    pub agent:    AgentId,
    pub title:    SmolStr,
    pub messages: Vec<ConversationMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExternalPairing {
    pub id:          PairingId,
    pub client_name: SmolStr,
    pub agent:       AgentId,
    pub credential:  CredentialId,
    pub revoked:     bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuditOutcome {
    Success,
    Denied,
    Cancelled,
    Stale,
    ProviderError,
    ToolError,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AuditEntry {
    pub timestamp:           DateTime<Utc>,
    pub actor:               ActorId,
    pub session:             SessionId,
    pub action:              ActionId,
    pub identity:            SmolStr,
    pub tool:                SmolStr,
    pub redacted_arguments:  String,
    pub approval:            Option<bool>,
    pub outcome:             AuditOutcome,
    pub resulting_versions:  BTreeMap<SmolStr, u64>,
    pub operation_sequences: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AiWorkspace {
    pub agents:        BTreeMap<AgentId, AgentProfile>,
    pub providers:     BTreeMap<ProviderProfileId, ProviderProfile>,
    pub conversations: BTreeMap<ConversationId, Conversation>,
    pub pairings:      BTreeMap<PairingId, ExternalPairing>,
    pub audit:         Vec<AuditEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiEdit {
    PutAgent(AgentProfile),
    RemoveAgent(AgentId),
    PutProvider(ProviderProfile),
    RemoveProvider(ProviderProfileId),
    PutConversation(Conversation),
    RemoveConversation(ConversationId),
    PutPairing(ExternalPairing),
    RemovePairing(PairingId),
    AppendAudit(AuditEntry),
    ClearAudit,
}

impl AiWorkspace {
    pub fn apply(&mut self, edit: AiEdit) {
        match edit {
            AiEdit::PutAgent(value) => {
                self.agents.insert(value.id, value);
            },
            AiEdit::RemoveAgent(id) => {
                self.agents.remove(&id);
            },
            AiEdit::PutProvider(value) => {
                self.providers.insert(value.id, value);
            },
            AiEdit::RemoveProvider(id) => {
                self.providers.remove(&id);
            },
            AiEdit::PutConversation(value) => {
                self.conversations.insert(value.id, value);
            },
            AiEdit::RemoveConversation(id) => {
                self.conversations.remove(&id);
            },
            AiEdit::PutPairing(value) => {
                self.pairings.insert(value.id, value);
            },
            AiEdit::RemovePairing(id) => {
                self.pairings.remove(&id);
            },
            AiEdit::AppendAudit(value) => self.audit.push(value),
            AiEdit::ClearAudit => self.audit.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durable_provider_profiles_contain_only_credential_references() {
        let profile = ProviderProfile {
            id:         ProviderProfileId::new(),
            label:      "Claude".into(),
            kind:       ProviderKind::Anthropic,
            endpoint:   None,
            credential: Some(CredentialId::new()),
        };
        let encoded = ron::ser::to_string(&profile).unwrap();
        assert!(encoded.contains("credential"));
        assert!(!encoded.contains("api_key"));
        assert!(!encoded.contains("password"));
    }

    #[test]
    fn audit_clear_does_not_remove_other_ai_state() {
        let mut workspace = AiWorkspace::default();
        let provider = ProviderProfile {
            id:         ProviderProfileId::new(),
            label:      "Local".into(),
            kind:       ProviderKind::Ollama,
            endpoint:   None,
            credential: None,
        };
        workspace.apply(AiEdit::PutProvider(provider.clone()));
        workspace.apply(AiEdit::ClearAudit);
        assert_eq!(workspace.providers.get(&provider.id), Some(&provider));
    }
}
