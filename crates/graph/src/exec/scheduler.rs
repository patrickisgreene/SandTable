use std::{collections::BTreeMap, time::Instant};

use bevy::{
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use smol_str::SmolStr;
use snd_app::{RunningState, core::WorkspaceHandle};
use snd_file::{
    GraphNodeId, RecordId, SndContents,
    listmap::{ListMapEdit, ListMapEditOperations},
};

use super::{
    EXECUTION_RECORD_ATTRIBUTE, ExecutionError, ExecutionRecord, ExecutionRunStatus,
    ExecutionState, NodeExecStatus, NodeExecutionResult, NodeRunStatus, PortValues, gpu,
    port_defaults::fill_default_inputs,
};
use crate::{ExecutionKind, NodeProperties, NodeRegistry, NodeTypePath, PortDefaults};

/// The in-flight run's own state -- populated wholesale by `editor::commands::RunTarget` (the
/// compiled order, and the port-level wiring between nodes), then drained by [`dispatch_ready_nodes`]/
/// [`poll_node_executions`]/[`finalize_completed_run`] as the run progresses. Reset to `default()`
/// once a run finishes; `ExecutionState.running` is the single source of truth for "is a run in
/// progress" (see `EXECUTION.md` 2.2's "one run in flight at a time") -- this resource just holds
/// that run's working data.
#[derive(Resource, Default)]
pub struct RunQueue {
    pub order:         Vec<Entity>,
    /// For each scheduled node, its input port name -> (source node, source's output port name),
    /// derived once from the compiled graph's `SndConnection`s.
    pub inputs_wiring: HashMap<Entity, BTreeMap<SmolStr, (Entity, SmolStr)>>,
    pub outputs:       HashMap<Entity, PortValues>,
    pub running:       HashMap<Entity, Task<Result<PortValues, ExecutionError>>>,
    pub node_ids:      HashMap<Entity, GraphNodeId>,
    pub record:        ExecutionRecord,
    pub started_at:    Option<Instant>,
}

/// For each node in `queue.order` still [`NodeExecStatus::Idle`] whose declared inputs are all
/// available (every upstream node it depends on is [`NodeExecStatus::Done`]), gathers those
/// inputs and either runs it inline (`ExecutionKind::Sync`) or spawns it onto the
/// `AsyncComputeTaskPool` (`ExecutionKind::Background`) -- see `EXECUTION.md` 2.2. A node with no
/// registered `CpuExecute` (organizational/passthrough) is treated as an immediate no-op success.
pub fn dispatch_ready_nodes(
    mut commands: Commands,
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    registry: NodeRegistry,
    nodes: Query<(&NodeTypePath, &NodeProperties, &PortDefaults)>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    let order = queue.order.clone();
    for node in order {
        if !matches!(state.node_status.get(&node), Some(NodeExecStatus::Idle)) {
            continue;
        }

        let deps = queue.inputs_wiring.get(&node).cloned().unwrap_or_default();
        let mut inputs = PortValues::new();
        let mut blocked = false;
        let mut upstream_failure: Option<SmolStr> = None;
        for (port_name, (source, source_port)) in &deps {
            match state.node_status.get(source) {
                Some(NodeExecStatus::Done) => {
                    match queue.outputs.get(source).and_then(|o| o.get(source_port)) {
                        Some(value) => {
                            inputs.insert(port_name.clone(), value.clone());
                        },
                        None => {
                            upstream_failure = Some(port_name.clone());
                            break;
                        },
                    }
                },
                Some(NodeExecStatus::Failed(_)) => {
                    upstream_failure = Some(port_name.clone());
                    break;
                },
                _ => {
                    blocked = true;
                    break;
                },
            }
        }

        if blocked {
            continue;
        }
        if let Some(port) = upstream_failure {
            finish_node(
                &mut queue,
                &mut state,
                node,
                Err(ExecutionError::MissingInput { port }),
            );
            continue;
        }

        let Ok((type_path, properties, defaults)) = nodes.get(node) else {
            finish_node(
                &mut queue,
                &mut state,
                node,
                Err(ExecutionError::NodeFailed {
                    message: "node entity is missing its type/properties components".into(),
                }),
            );
            continue;
        };

        let Some(descriptor) = registry.get_descriptor(&type_path.0, &properties.0) else {
            finish_node(&mut queue, &mut state, node, Ok(PortValues::new()));
            continue;
        };
        fill_default_inputs(&descriptor.ports(), defaults, &mut inputs);

        match descriptor.execution_kind() {
            ExecutionKind::Sync => {
                let Some(cpu_execute) = registry.get_cpu_execute(&type_path.0, &properties.0)
                else {
                    finish_node(&mut queue, &mut state, node, Ok(PortValues::new()));
                    continue;
                };
                let result = cpu_execute.execute(&inputs);
                finish_node(&mut queue, &mut state, node, result);
            },
            ExecutionKind::Background => {
                let Some(cpu_execute) = registry.get_cpu_execute(&type_path.0, &properties.0)
                else {
                    finish_node(&mut queue, &mut state, node, Ok(PortValues::new()));
                    continue;
                };
                let task =
                    AsyncComputeTaskPool::get().spawn(async move { cpu_execute.execute(&inputs) });
                queue.running.insert(node, task);
                state.node_status.insert(node, NodeExecStatus::Running);
            },
            ExecutionKind::Gpu => {
                let Some(gpu_execute) = registry.get_gpu_execute(&type_path.0, &properties.0)
                else {
                    finish_node(&mut queue, &mut state, node, Ok(PortValues::new()));
                    continue;
                };
                match gpu_execute.prepare(&inputs, &asset_server) {
                    Ok(spec) => {
                        let Some(input_image) = images.get(&spec.input) else {
                            finish_node(
                                &mut queue,
                                &mut state,
                                node,
                                Err(ExecutionError::NodeFailed {
                                    message: "GPU dispatch input image is not loaded".into(),
                                }),
                            );
                            continue;
                        };
                        let size = input_image.texture_descriptor.size;
                        let output = images.add(gpu::allocate_output_image(UVec2::new(
                            size.width,
                            size.height,
                        )));
                        commands.entity(node).insert(gpu::GpuComputeRequest {
                            shader: spec.shader,
                            input: spec.input,
                            output,
                        });
                        state.node_status.insert(node, NodeExecStatus::Running);
                    },
                    Err(err) => finish_node(&mut queue, &mut state, node, Err(err)),
                }
            },
        }
    }
}

/// Advances every [`RunQueue::running`] task, moving finished ones into [`RunQueue::outputs`]/
/// [`ExecutionState::node_status`] the same way [`dispatch_ready_nodes`]'s inline `Sync` path does.
pub fn poll_node_executions(mut queue: ResMut<RunQueue>, mut state: ResMut<ExecutionState>) {
    let running: Vec<Entity> = queue.running.keys().copied().collect();
    for node in running {
        let Some(task) = queue.running.get_mut(&node) else {
            continue;
        };
        let Some(result) = block_on(poll_once(task)) else {
            continue;
        };
        queue.running.remove(&node);
        finish_node(&mut queue, &mut state, node, result);
    }
}

/// Records `result` against `node`: `ExecutionState.node_status` (the live UI), `RunQueue.record`
/// (the persisted history entry, see [`finalize_completed_run`]), and `ExecutionState.error_count`
/// on failure.
pub(super) fn finish_node(
    queue: &mut RunQueue,
    state: &mut ExecutionState,
    node: Entity,
    result: Result<PortValues, ExecutionError>,
) {
    let graph_id = queue.node_ids.get(&node).copied();
    match result {
        Ok(outputs) => {
            if let Some(id) = graph_id {
                queue.record.nodes.insert(
                    id,
                    NodeExecutionResult {
                        status: NodeRunStatus::Done,
                        error:  None,
                    },
                );
            }
            queue.outputs.insert(node, outputs);
            state.node_status.insert(node, NodeExecStatus::Done);
        },
        Err(err) => {
            if let Some(id) = graph_id {
                queue.record.nodes.insert(
                    id,
                    NodeExecutionResult {
                        status: NodeRunStatus::Failed,
                        error:  Some(err.to_string()),
                    },
                );
            }
            state.error_count += 1;
            state.node_status.insert(node, NodeExecStatus::Failed(err));
        },
    }
}

/// Once every scheduled node has settled (`Done` or `Failed`) and nothing is still running, folds
/// the run's outcome into `ExecutionState` (for the live UI), persists `RunQueue.record` as a
/// fresh entry in the workspace's `executions` database (see `EXECUTION.md` 1.4/2.5), and moves
/// `RunningState` on to `Trace { id: Some(..) }` for that new record -- the counterpart of
/// `editor::commands::RunTarget` moving it to `Executing`. Then resets `RunQueue`, the counterpart
/// of `RunTarget` populating it. A no-op between runs (`RunQueue::order` empty) so this doesn't
/// refire once `RunningState::Executing` is next entered but before this frame's
/// `dispatch_ready_nodes` has run.
pub(crate) fn finalize_completed_run(
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    handle: Res<WorkspaceHandle>,
    mut files: ResMut<Assets<SndContents>>,
    mut next_running: ResMut<NextState<RunningState>>,
) {
    if queue.order.is_empty() || !queue.running.is_empty() {
        return;
    }
    let settled = queue.order.iter().all(|node| {
        matches!(
            state.node_status.get(node),
            Some(NodeExecStatus::Done) | Some(NodeExecStatus::Failed(_))
        )
    });
    if !settled {
        return;
    }

    let duration = queue
        .started_at
        .map(|started| started.elapsed())
        .unwrap_or_default();
    let failed = queue
        .order
        .iter()
        .any(|node| matches!(state.node_status.get(node), Some(NodeExecStatus::Failed(_))));

    queue.record.status = if failed {
        ExecutionRunStatus::Failed
    } else {
        ExecutionRunStatus::Succeeded
    };
    queue.record.duration = Some(duration);
    let order_len = queue.order.len();
    queue.record.log.push(format!(
        "run {} in {duration:?} ({} node(s), {} error(s))",
        if failed { "failed" } else { "succeeded" },
        order_len,
        state.error_count,
    ));

    state.running = false;
    state.last_duration = Some(duration);
    state.average_duration = Some(match state.average_duration {
        Some(average) => (average + duration) / 2,
        None => duration,
    });
    state.latest_log = queue.record.log.last().cloned();

    let id = RecordId::new_v4();
    next_running.set(RunningState::Trace { id: Some(id) });

    if let Some(mut file) = files.get_mut(&handle.0) {
        // `ListMapDatabase` has its own inherent `entry(&self, map, key, key2)` (a "look up one
        // value" method, unrelated to `BTreeMap::entry`) that shadows the one its `Deref`/
        // `DerefMut` to the underlying `BTreeMap<ListMapId, Vec<ListMapRevision<..>>>` would
        // otherwise expose -- the explicit `*` forces resolution to start at that `BTreeMap`
        // directly, matching the exact idiom `AddNode` uses for `GraphDatabase` (which has no such
        // shadowing method, so `file.graph.entry(..)` resolves the same way without needing this).
        (*file.executions).entry(id).or_insert_with(Vec::new);
        let checksum = file.executions.checksum();

        let mut ops = ListMapEditOperations::new();
        ops.push(ListMapEdit::UpdateAttribute(
            EXECUTION_RECORD_ATTRIBUTE.into(),
            queue.record.to_snd_data(),
        ));
        if let Err(errors) = file.executions.revise(id, checksum, ops) {
            warn!("finalize_completed_run: failed to persist execution record: {errors:?}");
        }
    } else {
        warn!("finalize_completed_run: workspace asset not loaded, execution record not persisted");
    }

    *queue = RunQueue::default();
}
