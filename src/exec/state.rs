use std::time::Duration;

use bevy::{platform::collections::HashMap, prelude::*};

use super::ExecutionError;

/// The live, in-memory counterpart to a persisted `execution::ExecutionRecord`: the scheduler
/// (see `EXECUTION.md` Phase 2) writes to this every frame a run is in progress, and the exec
/// panel (Phase 3) reads from it to drive `error_count_badge`/`status_panel`/`runtime_label`.
/// Keyed by `Entity` -- valid only for the current session's spawned cards, unlike a persisted
/// record which has to key by `GraphNodeId` instead (an `Entity` doesn't survive save/reload).
#[derive(Resource, Default)]
pub struct ExecutionState {
    pub running:          bool,
    pub error_count:      u32,
    pub last_duration:    Option<Duration>,
    pub average_duration: Option<Duration>,
    pub latest_log:       Option<String>,
    pub node_status:      HashMap<Entity, NodeExecStatus>,
}

#[derive(Debug, Clone, Default)]
pub enum NodeExecStatus {
    #[default]
    Idle,
    Running,
    Done,
    Failed(ExecutionError),
}
