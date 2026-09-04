use std::{collections::BTreeMap, time::Instant};

use bevy::{
    ecs::system::SystemState,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use snd_app::{
    RunningState,
    core::{WorkspaceHandle, WorkspaceViewedGraph},
};
use snd_exec::{
    ExecutionState, ExecutionTarget, NodeExecStatus, RunQueue, activate_entry_points,
    compile_execution_order, verify_graph,
};
use snd_file::{GraphNodeId, RawValue, SndConnection, SndContents, SndNodeData, graph::GraphState};
use snd_graph::{
    GraphTypeRegistry, NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath, PortDirection,
    PortRole, SubgraphBoundaryDirection, port_defaults_from_meta,
};

use crate::{edit::open_verification_failed_dialog, widgets::TargetKind};

/// The exec panel's per-row "Run" button (Phase 3) queues this against a targeted node: compiles
/// the subgraph its persisted [`TargetKind`] selects (see `EXECUTION.md` 2.1's Push/Pull
/// semantics) and hands the result to the Phase 2 scheduler (`execution::scheduler`). Rejects
/// (rather than queueing) if a run is already in progress -- see `EXECUTION.md` 2.2's "one run in
/// flight at a time".
pub struct RunTarget {
    pub node: Entity,
}

/// Runs every currently persisted push/pull target as independent queues sharing one scheduler
/// batch. Each target receives cloned runtime entities, so overlapping scopes execute safely.
pub struct RunAllTargets;

impl Command for RunAllTargets {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if world.resource::<ExecutionState>().running {
            return;
        }
        let (targets, live_nodes) = {
            let mut system = SystemState::<(
                Query<(&NodeGraphId, &TargetKind)>,
                Query<(Entity, &NodeGraphId)>,
            )>::new(world);
            let (target_query, node_query) = system.get(world).unwrap();
            let targets = target_query
                .iter()
                .map(|(id, kind)| (id.0, *kind))
                .collect::<Vec<_>>();
            (
                targets,
                node_query
                    .iter()
                    .map(|(entity, id)| (id.0, entity))
                    .collect::<HashMap<_, _>>(),
            )
        };
        if targets.is_empty() {
            return;
        }
        let Some(viewed) = world.resource::<WorkspaceViewedGraph>().0 else {
            return;
        };
        let handle = world.resource::<WorkspaceHandle>().0.clone();
        let expanded = {
            let mut system = SystemState::<(NodeRegistry, Res<Assets<SndContents>>)>::new(world);
            let (registry, files) = system.get(world).unwrap();
            files
                .get(&handle)
                .ok_or_else(|| "workspace asset not loaded".to_string())
                .and_then(|file| expand_graph(file, &registry, viewed, &mut Vec::new()))
        };
        let state = match expanded {
            Ok(expanded) => expanded.state,
            Err(error) => {
                world.resource_mut::<ExecutionState>().latest_log = Some(error);
                return;
            },
        };
        let failures = {
            let mut system = SystemState::<(NodeRegistry, Res<GraphTypeRegistry>)>::new(world);
            let (registry, types) = system.get(world).unwrap();
            verify_graph(&state, &registry, &types)
        };
        if !failures.is_empty() {
            open_verification_failed_dialog(world, failures);
            return;
        }

        let mut queue = RunQueue::default();
        for (target_index, (start, kind)) in targets.into_iter().enumerate() {
            let Ok(order) = compile_execution_order(&state, start, kind) else {
                despawn_temporary_nodes(world, &queue.temporary_nodes);
                return;
            };
            if target_index == 0 {
                queue.record.target = Some(ExecutionTarget { node: start, kind });
            } else {
                queue.records.push(snd_exec::ExecutionRecord {
                    target: Some(ExecutionTarget { node: start, kind }),
                    ..Default::default()
                });
            }
            let record_index = target_index.checked_sub(1);
            let mut entity_map = HashMap::new();
            let mut execution_inputs = HashSet::new();
            let mut execution_outputs = HashSet::new();
            for id in &order {
                let Some(data) = state.nodes.get(id) else {
                    continue;
                };
                let meta = state.node_meta.get(id);
                let Some(type_path) = meta
                    .and_then(|meta| meta.get("type_path"))
                    .and_then(RawValue::as_str)
                else {
                    continue;
                };
                let descriptor = {
                    let mut system = SystemState::<NodeRegistry>::new(world);
                    system.get(world).unwrap().get_descriptor(type_path, data)
                };
                let Some(descriptor) = descriptor else {
                    continue;
                };
                let entity = world
                    .spawn((
                        NodeGraphId(*id),
                        NodeTypePath(type_path.into()),
                        NodeProperties(data.clone()),
                        port_defaults_from_meta(meta),
                    ))
                    .id();
                entity_map.insert(*id, entity);
                queue.order.push(entity);
                queue.node_ids.insert(entity, *id);
                if let Some(&display) = live_nodes.get(id) {
                    queue.display_nodes.insert(entity, display);
                }
                queue.temporary_nodes.push(entity);
                if let Some(index) = record_index {
                    queue.record_of.insert(entity, index);
                }
                for (name, port) in descriptor.ports() {
                    if port.role != PortRole::Execution {
                        continue;
                    }
                    queue.flow_nodes.insert(entity);
                    match port.direction {
                        PortDirection::Input => {
                            execution_inputs.insert((entity, name));
                        },
                        PortDirection::Output => {
                            execution_outputs.insert((entity, name));
                        },
                    }
                }
            }
            let entries = entity_map
                .values()
                .copied()
                .filter(|entity| {
                    queue.flow_nodes.contains(entity)
                        && !execution_inputs.iter().any(|(node, _)| node == entity)
                })
                .collect::<Vec<_>>();
            if entity_map
                .values()
                .any(|entity| queue.flow_nodes.contains(entity))
                && entries.len() != 1
            {
                despawn_temporary_nodes(world, &queue.temporary_nodes);
                return;
            }
            queue.activated.extend(entries);
            for (from_id, to_id, connection) in &state.links {
                let (Some(&from_entity), Some(&to_entity)) =
                    (entity_map.get(from_id), entity_map.get(to_id))
                else {
                    continue;
                };
                let from = (from_entity, connection.from_port.clone());
                let to = (to_entity, connection.to_port.clone());
                if execution_outputs.contains(&from) && execution_inputs.contains(&to) {
                    queue.flow_wiring.entry(from).or_default().push(to_entity);
                } else {
                    queue
                        .inputs_wiring
                        .entry(to_entity)
                        .or_insert_with(BTreeMap::new)
                        .insert(connection.to_port.clone(), from);
                }
            }
        }
        activate_entry_points(&mut queue);
        queue.started_at = Some(Instant::now());
        let mut execution = world.resource_mut::<ExecutionState>();
        execution.running = true;
        execution.error_count = 0;
        execution.node_status = queue
            .order
            .iter()
            .map(|entity| (*entity, NodeExecStatus::Idle))
            .collect();
        *world.resource_mut::<RunQueue>() = queue;
        world
            .resource_mut::<NextState<RunningState>>()
            .set(RunningState::Executing);
    }
}

fn despawn_temporary_nodes(world: &mut World, nodes: &[Entity]) {
    for &node in nodes {
        if let Ok(entity) = world.get_entity_mut(node) {
            entity.despawn();
        }
    }
}

impl Command for RunTarget {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if world.resource::<ExecutionState>().running {
            warn!("RunTarget: a run is already in progress, ignoring");
            return;
        }

        let Some(&NodeGraphId(start)) = world.get::<NodeGraphId>(self.node) else {
            warn!("RunTarget: node {:?} has no NodeGraphId", self.node);
            return;
        };
        let Some(&kind) = world.get::<TargetKind>(self.node) else {
            warn!(
                "RunTarget: node {:?} isn't currently a Push/Pull target",
                self.node
            );
            return;
        };

        let Some(viewed) = world.resource::<WorkspaceViewedGraph>().0 else {
            warn!("RunTarget: no viewed graph");
            return;
        };
        let handle = world.resource::<WorkspaceHandle>().0.clone();
        let expanded = {
            let mut registry_state =
                SystemState::<(NodeRegistry, Res<Assets<SndContents>>)>::new(world);
            let (registry, files) = registry_state.get(world).unwrap();
            files
                .get(&handle)
                .ok_or_else(|| "workspace asset not loaded".to_string())
                .and_then(|file| expand_graph(file, &registry, viewed, &mut Vec::new()))
        };
        let state = match expanded {
            Ok(expanded) => expanded.state,
            Err(error) => {
                let mut execution = world.resource_mut::<ExecutionState>();
                execution.error_count += 1;
                execution.latest_log = Some(format!("run not started: {error}"));
                return;
            },
        };

        // Pre-flight verification (`design/system/SystemExecution.md`'s "2. Pre-flight
        // verification"): collects every cycle/missing-input problem across the fully-expanded
        // graph (subgraph contents included, unlike the live/inline check in
        // `snd_exec::GraphValidation`, which only ever sees the currently-viewed graph) before
        // anything is scheduled. In practice this should rarely trip once live validation has
        // already gated the Run action, but CLI-driven `sandtable run` has no live-editing session
        // to have validated anything continuously, and a `Subgraph` node's own contents aren't
        // covered by the viewed graph's live check either.
        let failures = {
            let mut registry_state =
                SystemState::<(NodeRegistry, Res<GraphTypeRegistry>)>::new(world);
            let (registry, types) = registry_state.get(world).unwrap();
            verify_graph(&state, &registry, &types)
        };
        if !failures.is_empty() {
            open_verification_failed_dialog(world, failures);
            return;
        }

        let order = match compile_execution_order(&state, start, kind) {
            Ok(order) => order,
            Err(err) => {
                let mut execution = world.resource_mut::<ExecutionState>();
                execution.error_count += 1;
                execution.latest_log = Some(format!("run not started: {err}"));
                return;
            },
        };

        let mut entity_map: HashMap<_, _> = {
            let mut system_state = SystemState::<Query<(Entity, &NodeGraphId)>>::new(world);
            system_state
                .get(world)
                .iter()
                .flatten()
                .map(|(entity, id)| (id.0, entity))
                .collect()
        };

        let mut queue = RunQueue::default();
        queue.record.target = Some(ExecutionTarget { node: start, kind });
        for id in &order {
            if entity_map.contains_key(id) {
                continue;
            }
            let Some(data) = state.nodes.get(id) else {
                continue;
            };
            let meta = state.node_meta.get(id);
            let Some(type_path) = meta
                .and_then(|meta| meta.get("type_path"))
                .and_then(RawValue::as_str)
            else {
                continue;
            };
            let entity = world
                .spawn((
                    NodeGraphId(*id),
                    NodeTypePath(type_path.into()),
                    NodeProperties(data.clone()),
                    port_defaults_from_meta(meta),
                ))
                .id();
            entity_map.insert(*id, entity);
            queue.temporary_nodes.push(entity);
        }
        for id in &order {
            let Some(&entity) = entity_map.get(id) else {
                warn!("RunTarget: compiled node {id} has no live card, skipping it");
                continue;
            };
            queue.order.push(entity);
            queue.node_ids.insert(entity, *id);
        }
        let scheduled: HashSet<Entity> = queue.order.iter().copied().collect();

        let (execution_inputs, execution_outputs): (HashSet<_>, HashSet<_>) = {
            let mut system_state = SystemState::<(
                NodeRegistry,
                Query<(Entity, &NodeTypePath, &NodeProperties)>,
            )>::new(world);
            let (registry, nodes) = system_state.get(world).unwrap();
            let mut inputs = HashSet::new();
            let mut outputs = HashSet::new();

            for (entity, type_path, properties) in nodes.iter() {
                if !scheduled.contains(&entity) {
                    continue;
                }
                let Some(descriptor) = registry.get_descriptor(&type_path.0, &properties.0) else {
                    continue;
                };
                for (name, port) in descriptor.ports() {
                    if port.role != PortRole::Execution {
                        continue;
                    }
                    queue.flow_nodes.insert(entity);
                    match port.direction {
                        PortDirection::Input => {
                            inputs.insert((entity, name));
                        },
                        PortDirection::Output => {
                            outputs.insert((entity, name));
                        },
                    }
                }
            }
            (inputs, outputs)
        };

        // An execution node without an execution input is a graph entry point (`OnRun` for a
        // root System graph). Reject ambiguous/missing entry points before any side effect runs.
        let entries = queue
            .flow_nodes
            .iter()
            .copied()
            .filter(|entity| !execution_inputs.iter().any(|(node, _)| node == entity))
            .collect::<Vec<_>>();
        if !queue.flow_nodes.is_empty() && entries.len() != 1 {
            for entity in queue.temporary_nodes.drain(..) {
                if let Ok(entity) = world.get_entity_mut(entity) {
                    entity.despawn();
                }
            }
            let mut execution = world.resource_mut::<ExecutionState>();
            execution.error_count += 1;
            execution.latest_log = Some(format!(
                "run not started: expected exactly one execution entry point, found {}",
                entries.len()
            ));
            return;
        }
        queue.activated.extend(entries);

        for (from_id, to_id, connection) in &state.links {
            let (Some(&from_entity), Some(&to_entity)) =
                (entity_map.get(from_id), entity_map.get(to_id))
            else {
                continue;
            };
            if !scheduled.contains(&from_entity) || !scheduled.contains(&to_entity) {
                continue;
            }
            let from = (from_entity, connection.from_port.clone());
            let to = (to_entity, connection.to_port.clone());
            if execution_outputs.contains(&from) && execution_inputs.contains(&to) {
                queue.flow_wiring.entry(from).or_default().push(to_entity);
            } else {
                queue
                    .inputs_wiring
                    .entry(to_entity)
                    .or_insert_with(BTreeMap::new)
                    .insert(connection.to_port.clone(), from);
            }
        }
        activate_entry_points(&mut queue);

        queue.started_at = Some(Instant::now());

        let mut execution = world.resource_mut::<ExecutionState>();
        execution.running = true;
        execution.error_count = 0;
        execution.node_status.clear();
        for &entity in &queue.order {
            execution.node_status.insert(entity, NodeExecStatus::Idle);
        }

        *world.resource_mut::<RunQueue>() = queue;
        world
            .resource_mut::<NextState<RunningState>>()
            .set(RunningState::Executing);
    }
}

pub struct ExpandedGraph {
    pub state: GraphState<SndNodeData, SndConnection>,
    inputs:    BTreeMap<smol_str::SmolStr, GraphNodeId>,
    outputs:   BTreeMap<smol_str::SmolStr, GraphNodeId>,
}

pub fn expand_graph(
    file: &SndContents,
    registry: &NodeRegistry<'_>,
    graph_id: GraphNodeId,
    stack: &mut Vec<GraphNodeId>,
) -> Result<ExpandedGraph, String> {
    if let Some(position) = stack.iter().position(|id| *id == graph_id) {
        let cycle = stack[position..]
            .iter()
            .chain(std::iter::once(&graph_id))
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" -> ");
        return Err(format!("subgraph nesting cycle: {cycle}"));
    }
    let source = file
        .graph
        .current_revision_state(graph_id)
        .map_err(|_| format!("nested graph {graph_id} does not exist or is unreadable"))?;
    stack.push(graph_id);
    let mut expanded = ExpandedGraph {
        state:   GraphState::default(),
        inputs:  BTreeMap::new(),
        outputs: BTreeMap::new(),
    };
    let mut children = HashMap::<GraphNodeId, ExpandedGraph>::new();

    for (node_id, data) in &source.nodes {
        let Some(type_path) = source
            .node_meta
            .get(node_id)
            .and_then(|meta| meta.get("type_path"))
            .and_then(RawValue::as_str)
        else {
            continue;
        };
        if let Some(boundary) = registry.get_subgraph_boundary(type_path, data) {
            let target = match boundary.boundary_direction() {
                SubgraphBoundaryDirection::Input => &mut expanded.inputs,
                SubgraphBoundaryDirection::Output => &mut expanded.outputs,
            };
            if target
                .insert(boundary.boundary_name().clone(), *node_id)
                .is_some()
            {
                return Err(format!(
                    "graph {graph_id} declares duplicate subgraph boundary '{}'",
                    boundary.boundary_name()
                ));
            }
            if expanded
                .state
                .nodes
                .insert(*node_id, data.clone())
                .is_some()
            {
                return Err(format!("nested graphs reuse node id {node_id}"));
            }
            if let Some(meta) = source.node_meta.get(node_id) {
                expanded.state.node_meta.insert(*node_id, meta.clone());
            }
            continue;
        }
        if let Some(subgraph) = registry.get_subgraph(type_path, data) {
            let target = subgraph
                .graph_id()
                .ok_or_else(|| format!("subgraph node {node_id} has no target graph"))?;
            let child = expand_graph(file, registry, target, stack)?;
            for (id, child_data) in &child.state.nodes {
                if expanded
                    .state
                    .nodes
                    .insert(*id, child_data.clone())
                    .is_some()
                {
                    return Err(format!("nested graphs reuse node id {id}"));
                }
            }
            expanded
                .state
                .links
                .extend(child.state.links.iter().cloned());
            expanded
                .state
                .node_meta
                .extend(child.state.node_meta.clone());
            children.insert(*node_id, child);
        } else {
            if expanded
                .state
                .nodes
                .insert(*node_id, data.clone())
                .is_some()
            {
                return Err(format!("nested graphs reuse node id {node_id}"));
            }
            if let Some(meta) = source.node_meta.get(node_id) {
                expanded.state.node_meta.insert(*node_id, meta.clone());
            }
        }
    }

    for (from, to, connection) in &source.links {
        let (from, from_port) = if let Some(child) = children.get(from) {
            (
                *child.outputs.get(&connection.from_port).ok_or_else(|| {
                    format!(
                        "subgraph node {from} has no output boundary '{}'",
                        connection.from_port
                    )
                })?,
                "__out".into(),
            )
        } else {
            (*from, connection.from_port.clone())
        };
        let (to, to_port) = if let Some(child) = children.get(to) {
            (
                *child.inputs.get(&connection.to_port).ok_or_else(|| {
                    format!(
                        "subgraph node {to} has no input boundary '{}'",
                        connection.to_port
                    )
                })?,
                "__in".into(),
            )
        } else {
            (*to, connection.to_port.clone())
        };
        expanded.state.links.push((
            from,
            to,
            SndConnection {
                from_port,
                to_port,
                quality: connection.quality,
            },
        ));
    }
    stack.pop();
    Ok(expanded)
}
