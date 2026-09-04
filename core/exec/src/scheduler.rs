use std::{
    collections::{BTreeMap, HashSet},
    time::Instant,
};

use bevy::{
    asset::RenderAssetUsages,
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use smol_str::SmolStr;
use snd_app::{
    RunningState,
    core::{VariableId, WorkspaceHandle, WorkspacePath},
};
use snd_extension::{ExtensionRegistry, ExtensionRequest, InvocationMode};
use snd_file::{
    GraphNodeId, GraphRef, RecordId, SndContents,
    graph::graph_type,
    listmap::{ListMapEdit, ListMapEditOperations},
};
use snd_graph::{
    ExtensionNode, MainThreadExecutionContext, NodeExecutionMode, NodeProperties, NodeRegistry,
    NodeTypePath, PlainValue, PortDefaults, RuntimeValue,
};

use super::{
    EXECUTION_RECORD_ATTRIBUTE, ExecutionError, ExecutionRecord, ExecutionRunStatus,
    ExecutionState, NodeExecStatus, NodeExecutionResult, NodeRunStatus, PortValues, gpu,
    port_defaults::fill_default_inputs,
};

#[derive(Resource, Default)]
pub struct SharedVariableValues(pub BTreeMap<VariableId, snd_file::RawValue>);

/// The in-flight scheduler batch. A single-target trigger uses `record`; a multi-target trigger
/// adds independent records and disjoint runtime entities through `records`/`record_of`. The
/// ordinary wiring/task maps can therefore remain shared without allowing overlapping targets
/// to share execution state. Reset to `default()` once the whole batch finishes.
#[derive(Resource, Default)]
pub struct RunQueue {
    pub order:              Vec<Entity>,
    /// For each scheduled node, its input port name -> (source node, source's output port name),
    /// derived once from the compiled graph's `SndConnection`s.
    pub inputs_wiring:      HashMap<Entity, BTreeMap<SmolStr, (Entity, SmolStr)>>,
    pub flow_wiring:        HashMap<(Entity, SmolStr), Vec<Entity>>,
    pub flow_nodes:         HashSet<Entity>,
    pub activated:          HashSet<Entity>,
    /// Pure nodes whose values are needed by an activated execution path.
    pub required:           HashSet<Entity>,
    pub flow_after_success: HashMap<Entity, Vec<SmolStr>>,
    pub outputs:            HashMap<Entity, PortValues>,
    pub running:            HashMap<Entity, Task<Result<PortValues, ExecutionError>>>,
    pub node_ids:           HashMap<Entity, GraphNodeId>,
    /// Runtime clone -> visible editor card used for aggregate batch status.
    pub display_nodes:      HashMap<Entity, Entity>,
    /// Headless ECS nodes materialized from nested persisted graphs for this run.
    pub temporary_nodes:    Vec<Entity>,
    pub record:             ExecutionRecord,
    /// Other independent target records sharing this scheduler queue.
    pub records:            Vec<ExecutionRecord>,
    /// Runtime entity to `records` index; absent entities belong to the primary record.
    pub record_of:          HashMap<Entity, usize>,
    pub started_at:         Option<Instant>,
}

fn set_node_status(
    queue: &RunQueue,
    state: &mut ExecutionState,
    node: Entity,
    status: NodeExecStatus,
) {
    state.node_status.insert(node, status);
    let Some(&display) = queue.display_nodes.get(&node) else {
        return;
    };
    let aggregate = queue
        .display_nodes
        .iter()
        .filter(|(_, candidate)| **candidate == display)
        .filter_map(|(runtime, _)| state.node_status.get(runtime))
        .max_by_key(|status| match status {
            NodeExecStatus::Failed(_) => 4,
            NodeExecStatus::Running => 3,
            NodeExecStatus::Done => 2,
            NodeExecStatus::Skipped => 1,
            NodeExecStatus::Idle => 0,
        })
        .cloned()
        .unwrap_or_default();
    state.node_status.insert(display, aggregate);
}

impl RunQueue {
    fn record_mut_for(&mut self, node: Entity) -> &mut ExecutionRecord {
        match self.record_of.get(&node).copied() {
            Some(index) => &mut self.records[index],
            None => &mut self.record,
        }
    }
}

/// For each node in `queue.order` still [`NodeExecStatus::Idle`] whose declared inputs are all
/// available (every upstream node it depends on is [`NodeExecStatus::Done`]), gathers those
/// inputs and either runs it inline (`NodeExecutionMode::Sync`) or spawns it onto the
/// `AsyncComputeTaskPool` (`NodeExecutionMode::Background`) -- see `EXECUTION.md` 2.2. A node with no
/// registered `CpuExecute` (organizational/passthrough) is treated as an immediate no-op success.
pub fn dispatch_ready_nodes(
    mut commands: Commands,
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    registry: NodeRegistry,
    extensions: Res<ExtensionRegistry>,
    nodes: Query<(&NodeTypePath, &NodeProperties, &PortDefaults)>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut shader_buffers: ResMut<Assets<bevy::render::storage::ShaderBuffer>>,
    mut variables: ResMut<SharedVariableValues>,
    workspace: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    compilers: Res<crate::GraphExecutionRegistry>,
    mut compile_cache: ResMut<crate::CompileArtifactCache>,
    workspace_path: Option<Res<WorkspacePath>>,
) {
    let order = queue.order.clone();
    for node in order {
        if !matches!(state.node_status.get(&node), Some(NodeExecStatus::Idle)) {
            continue;
        }
        if queue.flow_nodes.contains(&node) {
            if !queue.activated.contains(&node) {
                continue;
            }
        } else if !queue.flow_nodes.is_empty() && !queue.required.contains(&node) {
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
            finish_node(
                &mut queue,
                &mut state,
                node,
                Err(ExecutionError::NodeFailed {
                    message: format!(
                        "unknown or unsupported node type '{}'; legacy node aliases are not loaded",
                        type_path.0
                    ),
                }),
            );
            continue;
        };
        fill_default_inputs(&descriptor.ports(), defaults, &mut inputs);

        if queue.flow_nodes.contains(&node)
            && let Some(flow_execute) = registry.get_flow_execute(&type_path.0, &properties.0)
        {
            match flow_execute.activate(&inputs) {
                Ok(outputs) => {
                    queue.flow_after_success.insert(node, outputs);
                    finish_node(&mut queue, &mut state, node, Ok(PortValues::new()));
                },
                Err(error) => finish_node(&mut queue, &mut state, node, Err(error)),
            }
            continue;
        }

        let flow_outputs = descriptor
            .ports()
            .into_iter()
            .filter_map(|(name, port)| {
                (port.role == snd_graph::PortRole::Execution
                    && port.direction == snd_graph::PortDirection::Output)
                    .then_some(name)
            })
            .collect::<Vec<_>>();
        if !flow_outputs.is_empty() {
            queue.flow_after_success.insert(node, flow_outputs);
        }

        if let Some(extension_node) = descriptor.as_any().downcast_ref::<ExtensionNode>() {
            let request_inputs = match inputs
                .iter()
                .map(|(name, value)| match value {
                    RuntimeValue::Cpu(value) => Ok((name.clone(), value.to_raw_value())),
                    _ => Err(ExecutionError::NodeFailed {
                        message: format!(
                            "extension input '{name}' is not representable as RawValue yet"
                        ),
                    }),
                })
                .collect::<Result<_, _>>()
            {
                Ok(inputs) => inputs,
                Err(error) => {
                    finish_node(&mut queue, &mut state, node, Err(error));
                    continue;
                },
            };
            let request = ExtensionRequest {
                extension_id: extension_node.extension_id.clone(),
                node_type:    extension_node.node_type.clone(),
                properties:   extension_node.properties.clone(),
                inputs:       request_inputs,
                mode:         InvocationMode::Runtime,
            };
            let extensions = (*extensions).clone();
            let task = AsyncComputeTaskPool::get().spawn(async move {
                let outputs =
                    extensions
                        .invoke(&request)
                        .map_err(|error| ExecutionError::NodeFailed {
                            message: error.to_string(),
                        })?;
                outputs
                    .into_iter()
                    .map(|(name, value)| {
                        PlainValue::from_raw_value(&value)
                            .map(|value| (name, RuntimeValue::Cpu(value)))
                            .ok_or_else(|| ExecutionError::NodeFailed {
                                message: format!(
                                    "extension output has unsupported type '{}'",
                                    value.type_path
                                ),
                            })
                    })
                    .collect()
            });
            queue.running.insert(node, task);
            set_node_status(&queue, &mut state, node, NodeExecStatus::Running);
            continue;
        }

        match descriptor.execution_mode() {
            NodeExecutionMode::Sync => {
                let Some(cpu_execute) = registry.get_cpu_execute(&type_path.0, &properties.0)
                else {
                    finish_missing_executor(&mut queue, &mut state, node, &*descriptor, "CPU");
                    continue;
                };
                let result = cpu_execute.execute(&inputs);
                finish_node(&mut queue, &mut state, node, result);
            },
            NodeExecutionMode::MainThread => {
                let Some(execute) = registry.get_main_thread_execute(&type_path.0, &properties.0)
                else {
                    finish_missing_executor(
                        &mut queue,
                        &mut state,
                        node,
                        &*descriptor,
                        "main-thread",
                    );
                    continue;
                };
                let mut compile_graph = |reference: GraphRef,
                                         variable_values: &mut BTreeMap<
                    VariableId,
                    snd_file::RawValue,
                >| {
                    let file =
                        files
                            .get(&workspace.0)
                            .ok_or_else(|| ExecutionError::NodeFailed {
                                message: "workspace file is not loaded".into(),
                            })?;
                    let graph_type = graph_type(&file.graph, reference.0).to_string();
                    let mut context = crate::CompileContext {
                        graph_id: reference.0,
                        revision: file.graph.checksum(),
                        file,
                        variables: Some(variable_values),
                        extensions: Some(&extensions),
                        workspace_root: workspace_path.as_deref().and_then(|path| path.parent()),
                        resolved_artifacts: None,
                    };
                    compilers
                        .compile(&graph_type, &mut context, &mut compile_cache)
                        .map_err(|error| match error {
                            crate::CompileError::Pending => ExecutionError::CompilePending,
                            error => ExecutionError::NodeFailed {
                                message: error.to_string(),
                            },
                        })
                };
                let result = execute.execute(
                    &inputs,
                    &mut MainThreadExecutionContext {
                        images:        &mut images,
                        variables:     &mut variables.0,
                        compile_graph: &mut compile_graph,
                    },
                );
                if !matches!(result, Err(ExecutionError::CompilePending)) {
                    finish_node(&mut queue, &mut state, node, result);
                }
            },
            NodeExecutionMode::Background => {
                let Some(cpu_execute) = registry.get_cpu_execute(&type_path.0, &properties.0)
                else {
                    finish_missing_executor(
                        &mut queue,
                        &mut state,
                        node,
                        &*descriptor,
                        "background CPU",
                    );
                    continue;
                };
                let task =
                    AsyncComputeTaskPool::get().spawn(async move { cpu_execute.execute(&inputs) });
                queue.running.insert(node, task);
                set_node_status(&queue, &mut state, node, NodeExecStatus::Running);
            },
            NodeExecutionMode::Gpu => {
                let Some(gpu_execute) = registry.get_gpu_execute(&type_path.0, &properties.0)
                else {
                    finish_missing_executor(&mut queue, &mut state, node, &*descriptor, "GPU");
                    continue;
                };
                match gpu_execute.prepare_buffer(&inputs, &asset_server) {
                    Ok(Some(spec)) => {
                        let output =
                            shader_buffers.add(bevy::render::storage::ShaderBuffer::with_size(
                                spec.output_size.max(4),
                                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
                            ));
                        commands.entity(node).insert((
                            super::gpu_buffer::GpuBufferComputeRequest {
                                shader: spec.shader,
                                input: spec.input,
                                output,
                                parameters: spec.parameters,
                                workgroups: spec.workgroups,
                            },
                            super::gpu_buffer::GpuBufferDecoderComponent(spec.decode),
                        ));
                        set_node_status(&queue, &mut state, node, NodeExecStatus::Running);
                        continue;
                    },
                    Ok(None) => {},
                    Err(err) => {
                        finish_node(&mut queue, &mut state, node, Err(err));
                        continue;
                    },
                }
                match gpu_execute.prepare(&inputs, &asset_server) {
                    Ok(spec) => {
                        let Some(first_input) = spec.inputs.first() else {
                            finish_node(
                                &mut queue,
                                &mut state,
                                node,
                                Err(ExecutionError::NodeFailed {
                                    message: "GPU dispatch requires at least one input image"
                                        .into(),
                                }),
                            );
                            continue;
                        };
                        let Some(input_image) = images.get(first_input) else {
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
                        let source_size = input_image.texture_descriptor.size;
                        let size = spec
                            .output_size
                            .unwrap_or(UVec2::new(source_size.width, source_size.height));
                        let output =
                            images.add(gpu::allocate_output_image(UVec2::new(size.x, size.y)));
                        commands.entity(node).insert(gpu::GpuComputeRequest {
                            shader: spec.shader,
                            inputs: spec.inputs,
                            output,
                            parameters: spec.parameters,
                            output_port: spec.output_port,
                        });
                        set_node_status(&queue, &mut state, node, NodeExecStatus::Running);
                    },
                    Err(err) => finish_node(&mut queue, &mut state, node, Err(err)),
                }
            },
        }
    }
}

fn finish_missing_executor(
    queue: &mut RunQueue,
    state: &mut ExecutionState,
    node: Entity,
    descriptor: &dyn snd_graph::NodeSpec,
    mode: &str,
) {
    let has_value_output = descriptor.ports().values().any(|port| {
        port.direction == snd_graph::PortDirection::Output
            && port.role != snd_graph::PortRole::Execution
    });
    let result = if has_value_output {
        Err(ExecutionError::NodeFailed {
            message: format!(
                "node '{}' has no registered {mode} executor",
                descriptor.label()
            ),
        })
    } else {
        Ok(PortValues::new())
    };
    finish_node(queue, state, node, result);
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
                queue.record_mut_for(node).nodes.insert(
                    id,
                    NodeExecutionResult {
                        status:      NodeRunStatus::Done,
                        error:       None,
                        diagnostics: Vec::new(),
                    },
                );
            }
            queue.outputs.insert(node, outputs);
            set_node_status(queue, state, node, NodeExecStatus::Done);
            if let Some(flow_outputs) = queue.flow_after_success.remove(&node) {
                for output in flow_outputs {
                    if let Some(next_nodes) = queue.flow_wiring.get(&(node, output)).cloned() {
                        for next in next_nodes {
                            activate_node(queue, next);
                        }
                    }
                }
            }
        },
        Err(err) => {
            if let Some(id) = graph_id {
                queue.record_mut_for(node).nodes.insert(
                    id,
                    NodeExecutionResult {
                        status:      NodeRunStatus::Failed,
                        error:       Some(err.to_string()),
                        diagnostics: match &err {
                            ExecutionError::Diagnostics { diagnostics } => diagnostics.clone(),
                            _ => Vec::new(),
                        },
                    },
                );
            }
            state.error_count += 1;
            set_node_status(queue, state, node, NodeExecStatus::Failed(err));
        },
    }
}

/// Activates one execution node and recursively marks only its upstream value dependencies as
/// required. This keeps values exclusive to an unselected `Branch` path unevaluated.
fn activate_node(queue: &mut RunQueue, node: Entity) {
    if queue.flow_nodes.contains(&node) {
        queue.activated.insert(node);
    } else if !queue.required.insert(node) {
        return;
    }

    let dependencies = queue
        .inputs_wiring
        .get(&node)
        .into_iter()
        .flat_map(|ports| ports.values().map(|(source, _)| *source))
        .collect::<Vec<_>>();
    for dependency in dependencies {
        if !queue.flow_nodes.contains(&dependency) {
            activate_node(queue, dependency);
        }
    }
}

/// Seeds a queue after its value and execution wiring have both been populated.
pub fn activate_entry_points(queue: &mut RunQueue) {
    if queue.flow_nodes.is_empty() {
        queue.required.extend(queue.order.iter().copied());
        return;
    }

    let entries = queue.activated.drain().collect::<Vec<_>>();
    for entry in entries {
        activate_node(queue, entry);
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
    mut commands: Commands,
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    handle: Res<WorkspaceHandle>,
    mut files: ResMut<Assets<SndContents>>,
    mut next_running: ResMut<NextState<RunningState>>,
    type_registry: Res<AppTypeRegistry>,
) {
    if queue.order.is_empty() || !queue.running.is_empty() {
        return;
    }
    for node in queue.order.clone() {
        let inactive_flow = queue.flow_nodes.contains(&node) && !queue.activated.contains(&node);
        let unused_value = !queue.flow_nodes.contains(&node)
            && !queue.flow_nodes.is_empty()
            && !queue.required.contains(&node);
        if (inactive_flow || unused_value)
            && matches!(state.node_status.get(&node), Some(NodeExecStatus::Idle))
        {
            set_node_status(&queue, &mut state, node, NodeExecStatus::Skipped);
            if let Some(id) = queue.node_ids.get(&node).copied() {
                queue.record_mut_for(node).nodes.insert(
                    id,
                    NodeExecutionResult {
                        status:      NodeRunStatus::Skipped,
                        error:       None,
                        diagnostics: Vec::new(),
                    },
                );
            }
        }
    }
    let settled = queue.order.iter().all(|node| {
        matches!(
            state.node_status.get(node),
            Some(NodeExecStatus::Done)
                | Some(NodeExecStatus::Skipped)
                | Some(NodeExecStatus::Failed(_))
        )
    });
    if !settled {
        return;
    }

    let duration = queue
        .started_at
        .map(|started| started.elapsed())
        .unwrap_or_default();
    let finish_record = |record: &mut ExecutionRecord| {
        let record_failed = record
            .nodes
            .values()
            .any(|node| node.status == NodeRunStatus::Failed);
        record.status = if record_failed {
            ExecutionRunStatus::Failed
        } else {
            ExecutionRunStatus::Succeeded
        };
        record.duration = Some(duration);
        record.log.push(format!(
            "run {} in {duration:?} ({} node(s))",
            if record_failed { "failed" } else { "succeeded" },
            record.nodes.len(),
        ));
    };
    finish_record(&mut queue.record);
    for record in &mut queue.records {
        finish_record(record);
    }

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
        for (index, record) in std::iter::once(&queue.record)
            .chain(&queue.records)
            .enumerate()
        {
            let record_id = if index == 0 { id } else { RecordId::new_v4() };
            (*file.executions).entry(record_id).or_insert_with(Vec::new);
            let checksum = file.executions.checksum();
            let mut ops = ListMapEditOperations::new();
            ops.push(ListMapEdit::UpdateAttribute(
                EXECUTION_RECORD_ATTRIBUTE.into(),
                record.to_raw_value(&type_registry.read()),
            ));
            if let Err(errors) = file.executions.revise(record_id, checksum, ops) {
                warn!("finalize_completed_run: failed to persist execution record: {errors:?}");
            }
        }
    } else {
        warn!("finalize_completed_run: workspace asset not loaded, execution record not persisted");
    }

    for node in queue.temporary_nodes.drain(..) {
        commands.entity(node).despawn();
    }
    *queue = RunQueue::default();
}
