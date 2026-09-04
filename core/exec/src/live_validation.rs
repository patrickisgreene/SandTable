use bevy::prelude::*;
use snd_app::core::{WorkspaceHandle, WorkspaceViewedGraph};
use snd_file::{GraphNodeId, SndContents};
use snd_graph::{GraphTypeRegistry, NodeRegistry};

use crate::{VerificationFailure, verify_graph};

/// Live/continuous verification result for whichever graph [`WorkspaceViewedGraph`] currently
/// points at -- the primary path `design/system/SystemExecution.md`'s "Live validation" section
/// describes, recomputed by [`sync_graph_validation`] as the graph is edited rather than only at
/// trigger time. Scoped to the viewed graph's own nodes/links only -- unlike the trigger-time
/// pre-flight pass (`editor::commands::RunTarget`), this does not recurse into `Subgraph` nodes'
/// contents, so a problem hidden inside a collapsed subgraph won't show up here until that
/// subgraph itself is the viewed graph (the trigger-time pass still catches it either way).
#[derive(Resource, Default)]
pub struct GraphValidation {
    pub failures: Vec<VerificationFailure>,
}

impl GraphValidation {
    pub fn is_valid(&self) -> bool { self.failures.is_empty() }
}

/// Recomputes [`GraphValidation`] whenever the viewed graph changes or its file data does --
/// gated on [`WorkspaceViewedGraph`] switching or `Assets<SndContents>` change detection rather
/// than run unconditionally every frame, since deriving a graph's current state folds its whole
/// CRDT revision log (`SndGraphDatabase::current_revision_state`, O(revisions)).
pub(crate) fn sync_graph_validation(
    viewed: Res<WorkspaceViewedGraph>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    registry: NodeRegistry,
    types: Res<GraphTypeRegistry>,
    mut validation: ResMut<GraphValidation>,
    mut last_viewed: Local<Option<GraphNodeId>>,
) {
    let Some(viewed_id) = viewed.0 else {
        *last_viewed = None;
        if !validation.failures.is_empty() {
            validation.failures.clear();
        }
        return;
    };

    let viewed_changed = *last_viewed != Some(viewed_id);
    if !viewed_changed && !files.is_changed() {
        return;
    }
    *last_viewed = Some(viewed_id);

    let Some(file) = files.get(&handle.0) else {
        return;
    };
    let failures = match file.graph.current_revision_state(viewed_id) {
        Ok(state) => verify_graph(&state, &registry, &types),
        Err(_) => Vec::new(),
    };
    validation.failures = failures;
}
