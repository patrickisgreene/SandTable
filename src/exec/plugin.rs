use bevy::prelude::*;

use super::{
    ExecutionState, RunQueue, dispatch_ready_nodes, finalize_completed_run,
    images::register_pending_images, poll_node_executions,
};
use crate::app::RunningState;

pub struct ExecutionPlugin;

impl Plugin for ExecutionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExecutionState>()
            .init_resource::<RunQueue>();

        // Only meaningful while a run is actually in progress -- see `EXECUTION.md` 2.2.
        // `RunningState::Executing` is the single source of truth for that (see
        // `ExecutionState::running`'s own doc comment); no need to also check it here.
        app.add_systems(
            Update,
            (
                dispatch_ready_nodes,
                poll_node_executions,
                register_pending_images,
                finalize_completed_run,
            )
                .chain()
                .run_if(in_state(RunningState::Executing)),
        );
    }
}
