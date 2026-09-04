use chrono::Utc;
use smol_str::SmolStr;
use snd_file::ai::{AiActionContext, AuditEntry, AuditOutcome};

pub fn audit_entry(
    context: AiActionContext,
    identity: impl Into<SmolStr>,
    tool: impl Into<SmolStr>,
    arguments: String,
    outcome: AuditOutcome,
) -> AuditEntry {
    AuditEntry {
        timestamp: Utc::now(),
        actor: context.actor,
        session: context.session,
        action: context.action,
        identity: identity.into(),
        tool: tool.into(),
        redacted_arguments: arguments,
        approval: None,
        outcome,
        resulting_versions: Default::default(),
        operation_sequences: Vec::new(),
    }
}
