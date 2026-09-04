use bevy::prelude::*;
use snd_app::RunningState;

use super::{
    ExecutionRecord, ExecutionRunStatus, ExecutionState, ExecutionTarget, NodeExecutionResult,
    NodeRunStatus, RunQueue, dispatch_ready_nodes, finalize_completed_run,
    gpu::{GpuComputePlugin, poll_gpu_executions},
    gpu_buffer::{GpuBufferComputePlugin, poll_gpu_buffer_executions},
    images::register_pending_images,
    live_validation::sync_graph_validation,
    meshes::register_pending_meshes,
    poll_node_executions,
    shaders::register_pending_shaders,
};
use crate::{CompileArtifactCache, GraphExecutionKind, GraphExecutionRegistry, GraphValidation};

pub struct ExecutionPlugin;

impl Plugin for ExecutionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExecutionState>()
            .init_resource::<GraphExecutionRegistry>()
            .init_resource::<CompileArtifactCache>()
            .init_resource::<RunQueue>()
            .init_resource::<GraphValidation>()
            .init_resource::<crate::SharedVariableValues>()
            .register_type::<GraphExecutionKind>()
            .register_type::<snd_file::GraphRef>()
            // Registered so `ExecutionRecord::to_raw_value`/`from_raw_value` (RawValue's
            // TypedReflectSerializer/Deserializer round trip, `design/graph/Value.md`) can find
            // these types by `type_path` in `AppTypeRegistry`.
            .register_type::<ExecutionRecord>()
            .register_type::<ExecutionTarget>()
            .register_type::<crate::TargetKind>()
            .register_type::<ExecutionRunStatus>()
            .register_type::<NodeExecutionResult>()
            .register_type::<snd_app::NodeDiagnostic>()
            .register_type::<snd_app::DiagnosticSubject>()
            .register_type::<snd_app::DiagnosticSeverity>()
            .register_type::<NodeRunStatus>()
            .add_plugins((GpuComputePlugin, GpuBufferComputePlugin));

        // Only meaningful while a run is actually in progress -- see `EXECUTION.md` 2.2.
        // `RunningState::Executing` is the single source of truth for that (see
        // `ExecutionState::running`'s own doc comment); no need to also check it here.
        app.add_systems(
            Update,
            (
                dispatch_ready_nodes,
                poll_node_executions,
                poll_gpu_executions,
                poll_gpu_buffer_executions,
                register_pending_images,
                register_pending_shaders,
                register_pending_meshes,
                finalize_completed_run,
            )
                .chain()
                .run_if(in_state(RunningState::Executing)),
        );

        // Live validation (`design/system/SystemExecution.md`'s "Live validation" section) only
        // needs to run while the graph is actually editable -- it has nothing new to compute
        // during `Executing`/`Trace`/`Dialog`, since the graph can't change then.
        app.add_systems(
            Update,
            sync_graph_validation.run_if(in_state(RunningState::Edit)),
        );
    }
}
