use bevy::prelude::*;

use super::{
    ExecutionState, RunQueue, dispatch_ready_nodes, finalize_completed_run, poll_node_executions,
};
use crate::app::AppState;

pub struct ExecutionPlugin;

impl Plugin for ExecutionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExecutionState>()
            .init_resource::<RunQueue>();

        // Only meaningful while a run is actually in progress -- see `EXECUTION.md` 2.2.
        app.add_systems(
            Update,
            (
                dispatch_ready_nodes,
                poll_node_executions,
                finalize_completed_run,
            )
                .chain()
                .run_if(in_state(AppState::Running))
                .run_if(|state: Res<ExecutionState>| state.running),
        );
    }
}
