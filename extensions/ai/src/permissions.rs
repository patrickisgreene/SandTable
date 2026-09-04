use snd_file::ai::{CapabilityGroup, PermissionPolicy, ToolRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskClass {
    Normal,
    Destructive,
    ExternalExecution,
    BulkMutation,
    RevisionRestore,
    CredentialChange,
    SensitiveDisclosure,
}

pub fn is_allowed(policy: &PermissionPolicy, capability: CapabilityGroup, tool: &str) -> bool {
    match policy.tool_overrides.get(tool) {
        Some(ToolRule::Allow) => true,
        Some(ToolRule::Deny) => false,
        None => policy.capabilities.contains(&capability),
    }
}

pub fn requires_approval(risk: RiskClass) -> bool { risk != RiskClass::Normal }

/// Redacts the values of common credential-bearing fields before data crosses any AI boundary.
pub fn redact_json(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(fields) => {
            for (key, value) in fields {
                if matches!(
                    key.to_ascii_lowercase().as_str(),
                    "password" | "token" | "secret" | "api_key" | "authorization"
                ) {
                    *value = serde_json::Value::String("[REDACTED]".into());
                } else {
                    redact_json(value);
                }
            }
        },
        serde_json::Value::Array(values) => values.iter_mut().for_each(redact_json),
        _ => {},
    }
}
