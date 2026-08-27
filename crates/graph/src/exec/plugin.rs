use bevy::prelude::*;
use snd_app::RunningState;

use super::{
    ExecutionState, RunQueue, dispatch_ready_nodes, finalize_completed_run,
    gpu::{GpuComputePlugin, poll_gpu_executions},
    images::register_pending_images,
    meshes::register_pending_meshes,
    poll_node_executions,
    shaders::register_pending_shaders,
};

pub struct ExecutionPlugin;

impl Plugin for ExecutionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExecutionState>()
            .init_resource::<RunQueue>()
            .add_plugins(GpuComputePlugin);

        // Only meaningful while a run is actually in progress -- see `EXECUTION.md` 2.2.
        // `RunningState::Executing` is the single source of truth for that (see
        // `ExecutionState::running`'s own doc comment); no need to also check it here.
        app.add_systems(
            Update,
            (
                dispatch_ready_nodes,
                poll_node_executions,
                poll_gpu_executions,
                register_pending_images,
                register_pending_shaders,
                register_pending_meshes,
                finalize_completed_run,
            )
                .chain()
                .run_if(in_state(RunningState::Executing)),
        );
    }
}
