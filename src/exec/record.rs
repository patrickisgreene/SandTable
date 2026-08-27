use std::{collections::BTreeMap, time::Duration};

use bevy::prelude::warn;
use serde::{Deserialize, Serialize};
use snd_file::{GraphNodeId, SndData};

/// The `executions` list-map database's per-record attribute key an [`ExecutionRecord`] is stored
/// under -- see `EXECUTION.md` 1.4: one whole run's result as a single bincode-encoded
/// `SndData::Blob`, rather than flattened into many prefixed attribute keys.
pub const EXECUTION_RECORD_ATTRIBUTE: &str = "record";

/// One run's whole result -- overall status, timing, and a per-node outcome -- as stored in the
/// `executions` list-map database (see `SndContents::executions`) under [`EXECUTION_RECORD_ATTRIBUTE`].
/// Keyed by `GraphNodeId` rather than `Entity` (unlike the live `ExecutionState`): a persisted
/// record has to outlive the session that produced it, and an `Entity` doesn't survive
/// save/reload.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ExecutionRecord {
    pub status:   ExecutionRunStatus,
    pub duration: Option<Duration>,
    pub nodes:    BTreeMap<GraphNodeId, NodeExecutionResult>,
    pub log:      Vec<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionRunStatus {
    #[default]
    Running,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeExecutionResult {
    pub status: NodeRunStatus,
    /// The originating `ExecutionError`'s `Display` text -- kept as a plain message rather than
    /// the error type itself, so this record's on-disk shape doesn't have to track
    /// `ExecutionError`'s own (de)serialization forever.
    pub error:  Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRunStatus {
    Done,
    Failed,
}

impl ExecutionRecord {
    /// Encodes `self` the same way [`crate::node::NodeRegistry::to_node_data`] encodes a node's
    /// properties -- `bincode_next::serde` against [`snd_file::SND_FORMAT`] -- wrapped in
    /// [`SndData::Blob`] for storage under [`EXECUTION_RECORD_ATTRIBUTE`].
    pub fn to_snd_data(&self) -> SndData {
        match bincode_next::serde::encode_to_vec(self, snd_file::SND_FORMAT) {
            Ok(bytes) => SndData::Blob(bytes),
            Err(err) => {
                warn!("ExecutionRecord::to_snd_data: failed to encode record: {err}");
                SndData::Blob(Vec::new())
            },
        }
    }

    /// The inverse of [`to_snd_data`](Self::to_snd_data). `None` for anything other than a
    /// non-empty `SndData::Blob` (a fresh/unrecognized attribute), or a blob that fails to decode
    /// (e.g. this record's shape changed since it was saved).
    pub fn from_snd_data(data: &SndData) -> Option<Self> {
        let SndData::Blob(bytes) = data else {
            return None;
        };
        if bytes.is_empty() {
            return None;
        }
        match bincode_next::serde::decode_from_slice(bytes, snd_file::SND_FORMAT) {
            Ok((record, _)) => Some(record),
            Err(err) => {
                warn!("ExecutionRecord::from_snd_data: failed to decode record: {err}");
                None
            },
        }
    }
}
