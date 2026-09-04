use std::{collections::BTreeMap, time::Duration};

use bevy::{
    prelude::*,
    reflect::{
        TypeRegistry,
        serde::{TypedReflectDeserializer, TypedReflectSerializer},
    },
};
use serde::de::DeserializeSeed;
use snd_app::NodeDiagnostic;
use snd_file::{GraphNodeId, RawValue};

/// The `executions` list-map database's per-record attribute key an [`ExecutionRecord`] is stored
/// under -- see `EXECUTION.md` 1.4: one whole run's result as a single [`RawValue`] (RON-encoded
/// via `bevy_reflect`, per `design/graph/Value.md`), rather than flattened into many prefixed
/// attribute keys.
pub const EXECUTION_RECORD_ATTRIBUTE: &str = "record";

/// One run's whole result -- overall status, timing, and a per-node outcome -- as stored in the
/// `executions` list-map database (see `SndContents::executions`) under [`EXECUTION_RECORD_ATTRIBUTE`].
/// Keyed by `GraphNodeId` rather than `Entity` (unlike the live `ExecutionState`): a persisted
/// record has to outlive the session that produced it, and an `Entity` doesn't survive
/// save/reload.
#[derive(Debug, Default, Clone, Reflect)]
#[reflect(Default)]
pub struct ExecutionRecord {
    /// Target that produced this record. Older records deserialize with no target metadata.
    pub target:   Option<ExecutionTarget>,
    pub status:   ExecutionRunStatus,
    pub duration: Option<Duration>,
    pub nodes:    BTreeMap<GraphNodeId, NodeExecutionResult>,
    pub log:      Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect)]
pub struct ExecutionTarget {
    pub node: GraphNodeId,
    pub kind: crate::TargetKind,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Reflect)]
pub enum ExecutionRunStatus {
    #[default]
    Running,
    Succeeded,
    Failed,
}

#[derive(Debug, Default, Clone, Reflect)]
#[reflect(Default)]
pub struct NodeExecutionResult {
    pub status:      NodeRunStatus,
    /// The originating `ExecutionError`'s `Display` text -- kept as a plain message rather than
    /// the error type itself, so this record's on-disk shape doesn't have to track
    /// `ExecutionError`'s own (de)serialization forever.
    pub error:       Option<String>,
    /// Machine-readable details for new records. Empty when loading a legacy text-only result.
    pub diagnostics: Vec<NodeDiagnostic>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Reflect)]
pub enum NodeRunStatus {
    Done,
    Skipped,
    #[default]
    Failed,
}

impl ExecutionRecord {
    /// Encodes `self` into a [`RawValue`] the same way [`crate::node::NodeRegistry::to_node_data`]
    /// encodes a node's properties -- `bevy_reflect`'s `TypedReflectSerializer` against `registry`,
    /// RON-encoded -- for storage under [`EXECUTION_RECORD_ATTRIBUTE`]. `registry` comes from the
    /// caller's own `Res<AppTypeRegistry>` (a Bevy system already has one); `ExecutionRecord` and
    /// its constituent types must be registered (`app.register_type::<ExecutionRecord>()`, see
    /// [`super::plugin::ExecutionPlugin`]) for this to round-trip.
    pub fn to_raw_value(&self, registry: &TypeRegistry) -> RawValue {
        let serializer = TypedReflectSerializer::new(self, registry);
        match ron::ser::to_string(&serializer) {
            Ok(ron) => RawValue {
                type_path: Self::type_path().into(),
                bytes:     ron.into_bytes(),
            },
            Err(err) => {
                warn!("ExecutionRecord::to_raw_value: failed to encode record: {err}");
                RawValue {
                    type_path: Self::type_path().into(),
                    bytes:     Vec::new(),
                }
            },
        }
    }

    /// The inverse of [`to_raw_value`](Self::to_raw_value). `None` for a `RawValue` whose
    /// `type_path` isn't a registered/recognized `ExecutionRecord` (a fresh/unrecognized
    /// attribute), or whose bytes fail to decode (e.g. this record's shape changed since it was
    /// saved).
    pub fn from_raw_value(value: &RawValue, registry: &TypeRegistry) -> Option<Self> {
        if value.bytes.is_empty() {
            return None;
        }
        let registration = registry.get_with_type_path(&value.type_path)?;
        let reflect_deserializer = TypedReflectDeserializer::new(registration, registry);
        let mut deserializer = match ron::Deserializer::from_bytes(&value.bytes) {
            Ok(deserializer) => deserializer,
            Err(err) => {
                warn!(
                    "ExecutionRecord::from_raw_value: failed to construct RON deserializer: {err}"
                );
                return None;
            },
        };
        let partial = match reflect_deserializer.deserialize(&mut deserializer) {
            Ok(partial) => partial,
            Err(err) => {
                warn!("ExecutionRecord::from_raw_value: failed to decode record: {err}");
                return None;
            },
        };
        let from_reflect = registration.data::<ReflectFromReflect>()?;
        from_reflect
            .from_reflect(&*partial)?
            .downcast::<Self>()
            .ok()
            .map(|boxed| *boxed)
    }
}
