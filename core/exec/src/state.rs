use std::time::Duration;

use bevy::{
    asset::Handle, image::Image, platform::collections::HashMap, prelude::*, render::mesh::Mesh,
};
use smol_str::SmolStr;

use super::ExecutionError;

/// The live, in-memory counterpart to a persisted `execution::ExecutionRecord`: the scheduler
/// (see `EXECUTION.md` Phase 2) writes to this every frame a run is in progress, and the exec
/// panel (Phase 3) reads from it to drive `error_count_badge`/`status_panel`/`runtime_label`.
/// Keyed by `Entity` -- valid only for the current session's spawned cards, unlike a persisted
/// record which has to key by `GraphNodeId` instead (an `Entity` doesn't survive save/reload).
#[derive(Resource, Default)]
pub struct ExecutionState {
    /// Mirrors `RunningState::Executing` for the whole active batch -- the two are set/cleared together
    /// by `editor::commands::RunTarget`/`finalize_completed_run`, so they can't drift. This field
    /// stays a plain `bool` (rather than being replaced by a `RunningState` read) purely so
    /// UI-facing code in this module doesn't need a `RunningState` import; `RunningState` is the
    /// actual state machine `run_if`s gate on.
    pub running:          bool,
    pub error_count:      u32,
    pub last_duration:    Option<Duration>,
    pub average_duration: Option<Duration>,
    pub latest_log:       Option<String>,
    pub node_status:      HashMap<Entity, NodeExecStatus>,
    /// Every node output that has ever resolved to a real `Handle<Image>`, by node entity then
    /// port name. Unlike `RunQueue.outputs`, this is never cleared between runs -- it's the
    /// stable source `nodes::preview_image::sync_preview_image` reads from, so a `PreviewImage`
    /// card keeps showing its last-loaded image even after `RunQueue` resets at the end of the
    /// run that produced it (see `exec::images::register_pending_images`).
    pub node_images:      HashMap<Entity, HashMap<SmolStr, Handle<Image>>>,
    /// The `Mesh` counterpart of `node_images` -- see that field's doc comment. Populated by
    /// `exec::meshes::register_pending_meshes`, read by a future mesh preview node.
    pub node_meshes:      HashMap<Entity, HashMap<SmolStr, Handle<Mesh>>>,
}

#[derive(Debug, Clone, Default)]
pub enum NodeExecStatus {
    #[default]
    Idle,
    Running,
    Done,
    Skipped,
    Failed(ExecutionError),
}
