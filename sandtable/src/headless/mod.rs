//! `sandtable run`'s headless orchestration (`design/app/CliArgs.md`) -- resolves `--graph`,
//! runs the same pre-flight verification (`snd_exec::verify_graph`) the interactive editor's
//! `RunTarget` command does, dispatches the resolved target(s), and exits with the right code
//! once everything settles. No window, no UI to click through -- see [`crate::SandTablePlugins`]'s
//! `headless` field for how the surrounding `App` itself is set up (no winit, no primary window).
//!
//! Multiple targets run as independent members of one scheduler batch unless `--sequential` is
//! passed. Each member owns disjoint runtime entities and its own execution record, so overlapping
//! scopes can execute concurrently without sharing task/GPU/output state. Graph expansion is
//! shared with the editor, including nested `Subgraph` nodes.

use std::collections::{BTreeMap, HashMap, VecDeque};

use bevy::{app::AppExit, prelude::*};
use snd_app::{
    RunningState,
    core::{WorkspaceHandle, WorkspaceViewedGraph},
};
use snd_editor::edit::commands::expand_graph;
use snd_exec::{
    ExecutionState, ExecutionTarget, NodeExecStatus, RunQueue, TargetKind, activate_entry_points,
    compile_execution_order, persisted_targets, sequential_target_order, verify_graph,
};
use snd_file::{GraphNodeId, RawValue, SndContents, graph::resolve_graph_ref};
use snd_graph::{NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath, port_defaults_from_meta};

/// `snd_app::RunDirection` under a local alias, so this module's own `TargetKind` conversion
/// reads naturally.
pub type CliRunDirection = snd_app::RunDirection;

fn direction_to_target_kind(direction: CliRunDirection) -> TargetKind {
    match direction {
        CliRunDirection::Push => TargetKind::Push,
        CliRunDirection::Pull => TargetKind::Pull,
    }
}

pub struct HeadlessRunPlugin {
    pub graph:      String,
    pub target:     Option<String>,
    pub direction:  CliRunDirection,
    pub sequential: bool,
}

impl Plugin for HeadlessRunPlugin {
    fn build(&self, app: &mut App) {
        // `sequential` isn't branched on -- see this module's own doc comment's first scope
        // note: every target already runs one at a time regardless, pending a scheduler change.
        app.insert_resource(HeadlessRunArgs {
            graph:      self.graph.clone(),
            target:     self.target.clone(),
            direction:  self.direction,
            sequential: self.sequential,
        })
        .init_resource::<HeadlessExitCode>()
        .init_resource::<RemainingTargets>();

        app.add_systems(OnEnter(RunningState::Edit), start_headless_run);
        app.add_systems(
            Update,
            advance_headless_run.run_if(not(resource_exists::<HeadlessDone>)),
        );
    }
}

#[derive(Resource, Clone)]
struct HeadlessRunArgs {
    graph:      String,
    target:     Option<String>,
    direction:  CliRunDirection,
    sequential: bool,
}

/// The exit code `main()` (`crates/sandtable/src/bin/sandtable.rs`) reads back out once the
/// headless `App` sends `AppExit` -- `design/app/CliArgs.md`'s "Exact exit code scheme" section:
/// `0` on success, `1` on any error (verification failure, mid-run execution error, file-not-found
/// or unresolvable `--graph`/`--target`), no granular per-failure-kind scheme.
#[derive(Resource, Default, Clone, Copy)]
pub struct HeadlessExitCode(pub u8);

/// The targets still to run, one at a time -- populated once by [`start_headless_run`], drained
/// by [`advance_headless_run`] as each settles.
#[derive(Resource, Default)]
struct RemainingTargets(VecDeque<(GraphNodeId, TargetKind)>);

/// Marks that the whole sequence has stopped -- every target ran (or none were queued), or
/// something failed badly enough to abort early (graph/target resolution, verification). Once
/// present, [`advance_headless_run`] stops running (see its `run_if`) -- otherwise it would keep
/// firing every frame after `AppExit` is sent but before the runner actually stops the app.
#[derive(Resource)]
struct HeadlessDone;

fn exit(commands: &mut Commands, app_exit: &mut MessageWriter<AppExit>, code: u8) {
    commands.insert_resource(HeadlessExitCode(code));
    commands.insert_resource(HeadlessDone);
    app_exit.write(if code == 0 {
        AppExit::Success
    } else {
        AppExit::from_code(code)
    });
}

/// Resolves `--graph`/`--target`, runs pre-flight verification, and either aborts (bad
/// resolution, or [`verify_graph`] found problems) or seeds [`RemainingTargets`] and kicks off the
/// first one. Runs exactly once, on first entering [`RunningState::Edit`] -- i.e. as soon as the
/// workspace file has finished loading (the last `load::present` stage before
/// `AppState::Running`/`RunningState::Edit` is reached).
fn start_headless_run(
    args: Res<HeadlessRunArgs>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    registry: NodeRegistry,
    types: Res<snd_graph::GraphTypeRegistry>,
    mut viewed: ResMut<WorkspaceViewedGraph>,
    mut remaining: ResMut<RemainingTargets>,
    mut next_running: ResMut<NextState<RunningState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut commands: Commands,
) {
    let Some(file) = files.get(&handle.0) else {
        eprintln!("sandtable run: workspace file failed to load");
        exit(&mut commands, &mut app_exit, 1);
        return;
    };

    let Some(graph_id) = resolve_graph_ref(&file.graph, &args.graph) else {
        eprintln!("sandtable run: no graph matches '{}'", args.graph);
        exit(&mut commands, &mut app_exit, 1);
        return;
    };
    viewed.0 = Some(graph_id);

    let Ok(source_state) = file.graph.current_revision_state(graph_id) else {
        eprintln!(
            "sandtable run: graph '{}' has no readable state",
            args.graph
        );
        exit(&mut commands, &mut app_exit, 1);
        return;
    };

    let state = match expand_graph(file, &registry, graph_id, &mut Vec::new()) {
        Ok(expanded) => expanded.state,
        Err(error) => {
            eprintln!("sandtable run: {error}");
            exit(&mut commands, &mut app_exit, 1);
            return;
        },
    };
    let failures = verify_graph(&state, &registry, &types);
    if !failures.is_empty() {
        eprintln!("sandtable run: graph has {} problem(s):", failures.len());
        for failure in &failures {
            eprintln!("  {}: {}", failure.node, failure.describe());
        }
        exit(&mut commands, &mut app_exit, 1);
        return;
    }

    let targets: Vec<(GraphNodeId, TargetKind)> = match &args.target {
        Some(target) => match target.parse::<GraphNodeId>() {
            Ok(id) if source_state.nodes.contains_key(&id) => {
                vec![(id, direction_to_target_kind(args.direction))]
            },
            _ => {
                eprintln!("sandtable run: target '{target}' is not a node in this graph");
                exit(&mut commands, &mut app_exit, 1);
                return;
            },
        },
        None => persisted_targets(&source_state),
    };

    if targets.is_empty() {
        eprintln!("sandtable run: no push/pull targets to run");
        exit(&mut commands, &mut app_exit, 0);
        return;
    }

    if !args.sequential && targets.len() > 1 {
        if !dispatch_parallel_targets(
            &targets,
            &state,
            &mut commands,
            &mut next_running,
            &registry,
        ) {
            exit(&mut commands, &mut app_exit, 1);
        }
        return;
    }

    let ordered = sequential_target_order(&source_state, &targets);
    let by_id: HashMap<GraphNodeId, TargetKind> = targets.into_iter().collect();
    remaining.0 = ordered
        .into_iter()
        .filter_map(|id| by_id.get(&id).map(|&kind| (id, kind)))
        .collect();

    if !dispatch_next_target(
        &mut remaining,
        &mut commands,
        &mut next_running,
        graph_id,
        &registry,
        file,
    ) {
        exit(&mut commands, &mut app_exit, 1);
    }
}

/// Once the in-flight target settles (`RunningState` reaches `Trace { .. }`, same signal
/// `editor::commands::RunTarget` itself waits on via `snd_exec::scheduler::finalize_completed_run`),
/// starts the next queued target, or -- once none remain -- reports the aggregate exit code and
/// sends `AppExit`. `ExecutionState::error_count` is read *before* the next target's dispatch
/// resets it (`dispatch_next_target`'s own "start of a run" reset, matching `RunTarget`'s).
fn advance_headless_run(
    state: Res<State<RunningState>>,
    execution: Res<ExecutionState>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    registry: NodeRegistry,
    viewed: Res<WorkspaceViewedGraph>,
    mut remaining: ResMut<RemainingTargets>,
    mut exit_code: ResMut<HeadlessExitCode>,
    mut next_running: ResMut<NextState<RunningState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut commands: Commands,
) {
    if !matches!(state.get(), RunningState::Trace { .. }) {
        return;
    }
    if execution.error_count > 0 {
        exit_code.0 = 1;
    }

    let (Some(graph_id), Some(file)) = (viewed.0, files.get(&handle.0)) else {
        exit(&mut commands, &mut app_exit, exit_code.0);
        return;
    };

    if remaining.0.is_empty() {
        exit(&mut commands, &mut app_exit, exit_code.0);
        return;
    }

    if !dispatch_next_target(
        &mut remaining,
        &mut commands,
        &mut next_running,
        graph_id,
        &registry,
        file,
    ) {
        exit(&mut commands, &mut app_exit, 1);
    }
}

/// Pops the next `(GraphNodeId, TargetKind)` off `remaining` and populates a fresh [`RunQueue`]
/// for it -- the same node-materialization/wiring shape `editor::commands::RunTarget::apply` uses,
/// just sourcing `start`/`kind` from CLI resolution instead of a UI-clicked entity's own
/// `NodeGraphId`/`TargetKind` components (a headless invocation has no such entity). Kept as its
/// own function, duplicated from `RunTarget` rather than shared with it, so the already-compiling,
/// UI-driven path in `snd_editor` isn't put at risk by this module's own (unverified) changes.
/// Returns `false` on a genuine failure (couldn't read the graph, found a cycle -- shouldn't
/// happen post-verification, but handled defensively rather than left to panic, or more/less than
/// one execution entry point) -- callers translate that into an error exit. Popping an empty
/// `remaining` returns `true` (nothing left to do is not itself a failure); both call sites only
/// ever call this with a non-empty queue, so that's unreachable in practice, not a real case.
fn dispatch_next_target(
    remaining: &mut RemainingTargets,
    commands: &mut Commands,
    next_running: &mut NextState<RunningState>,
    graph_id: GraphNodeId,
    registry: &NodeRegistry,
    file: &SndContents,
) -> bool {
    let Some((start, kind)) = remaining.0.pop_front() else {
        return true;
    };
    let state = match expand_graph(file, registry, graph_id, &mut Vec::new()) {
        Ok(expanded) => expanded.state,
        Err(error) => {
            eprintln!("sandtable run: {error}");
            return false;
        },
    };
    let Ok(order) = compile_execution_order(&state, start, kind) else {
        eprintln!("sandtable run: target {start} is part of a cycle");
        return false;
    };

    let mut queue = RunQueue::default();
    queue.record.target = Some(ExecutionTarget { node: start, kind });
    let mut entity_of: HashMap<GraphNodeId, Entity> = HashMap::new();
    // `Execution`-role ports per spawned entity -- mirrors `RunTarget::apply`'s own
    // `execution_inputs`/`execution_outputs` pass, just folded into this same loop since (unlike
    // `RunTarget`, which queries already-spawned components) `data`/the node's port descriptor
    // are both already in hand here, straight from persisted `GraphState`.
    let mut execution_inputs: std::collections::HashSet<(Entity, smol_str::SmolStr)> =
        Default::default();
    let mut execution_outputs: std::collections::HashSet<(Entity, smol_str::SmolStr)> =
        Default::default();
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
        let Some(descriptor) = registry.get_descriptor(type_path, data) else {
            continue;
        };
        let entity = commands
            .spawn((
                NodeGraphId(*id),
                NodeTypePath(type_path.into()),
                NodeProperties(data.clone()),
                port_defaults_from_meta(meta),
            ))
            .id();
        entity_of.insert(*id, entity);
        queue.order.push(entity);
        queue.node_ids.insert(entity, *id);
        queue.temporary_nodes.push(entity);

        for (name, port) in descriptor.ports() {
            if port.role != snd_graph::PortRole::Execution {
                continue;
            }
            queue.flow_nodes.insert(entity);
            match port.direction {
                snd_graph::PortDirection::Input => {
                    execution_inputs.insert((entity, name));
                },
                snd_graph::PortDirection::Output => {
                    execution_outputs.insert((entity, name));
                },
            }
        }
    }

    // An execution node without an execution input is a graph entry point -- same "exactly one
    // entry point" rule `RunTarget::apply` enforces. Unlike that command (which can show the
    // problem in a dialog), a headless run just fails outright: no window to show anything in.
    let entries: Vec<Entity> = queue
        .flow_nodes
        .iter()
        .copied()
        .filter(|entity| !execution_inputs.iter().any(|(node, _)| node == entity))
        .collect();
    if !queue.flow_nodes.is_empty() && entries.len() != 1 {
        eprintln!(
            "sandtable run: expected exactly one execution entry point in this target, found {}",
            entries.len()
        );
        return false;
    }
    queue.activated.extend(entries);

    for (from_id, to_id, connection) in &state.links {
        let (Some(&from_entity), Some(&to_entity)) = (entity_of.get(from_id), entity_of.get(to_id))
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
                .insert(
                    connection.to_port.clone(),
                    (from_entity, connection.from_port.clone()),
                );
        }
    }

    activate_entry_points(&mut queue);

    commands.insert_resource(ExecutionState {
        running: true,
        error_count: 0,
        node_status: queue
            .order
            .iter()
            .map(|&entity| (entity, NodeExecStatus::Idle))
            .collect(),
        ..Default::default()
    });
    commands.insert_resource(queue);
    next_running.set(RunningState::Executing);
    true
}

/// Compiles every target into one scheduler resource while giving each target its own runtime
/// entities, wiring, and execution record. This deliberately does not merge overlapping DAGs:
/// an overlapping node is spawned and executed once per target.
fn dispatch_parallel_targets(
    targets: &[(GraphNodeId, TargetKind)],
    state: &snd_file::graph::GraphState<snd_file::SndNodeData, snd_file::SndConnection>,
    commands: &mut Commands,
    next_running: &mut NextState<RunningState>,
    registry: &NodeRegistry,
) -> bool {
    let mut queue = RunQueue::default();

    for (target_index, &(start, kind)) in targets.iter().enumerate() {
        let Ok(order) = compile_execution_order(state, start, kind) else {
            eprintln!("sandtable run: target {start} is part of a cycle");
            return false;
        };
        let record_index = target_index.checked_sub(1);
        if target_index == 0 {
            queue.record.target = Some(ExecutionTarget { node: start, kind });
        } else {
            queue.records.push(snd_exec::ExecutionRecord {
                target: Some(ExecutionTarget { node: start, kind }),
                ..Default::default()
            });
        }

        let mut entity_of = HashMap::new();
        let mut execution_inputs = std::collections::HashSet::new();
        let mut execution_outputs = std::collections::HashSet::new();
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
            let Some(descriptor) = registry.get_descriptor(type_path, data) else {
                continue;
            };
            let entity = commands
                .spawn((
                    NodeGraphId(*id),
                    NodeTypePath(type_path.into()),
                    NodeProperties(data.clone()),
                    port_defaults_from_meta(meta),
                ))
                .id();
            entity_of.insert(*id, entity);
            queue.order.push(entity);
            queue.node_ids.insert(entity, *id);
            queue.temporary_nodes.push(entity);
            if let Some(index) = record_index {
                queue.record_of.insert(entity, index);
            }
            for (name, port) in descriptor.ports() {
                if port.role != snd_graph::PortRole::Execution {
                    continue;
                }
                queue.flow_nodes.insert(entity);
                match port.direction {
                    snd_graph::PortDirection::Input => {
                        execution_inputs.insert((entity, name));
                    },
                    snd_graph::PortDirection::Output => {
                        execution_outputs.insert((entity, name));
                    },
                }
            }
        }

        let entries = queue
            .flow_nodes
            .iter()
            .copied()
            .filter(|entity| {
                entity_of.values().any(|candidate| candidate == entity)
                    && !execution_inputs.iter().any(|(node, _)| node == entity)
            })
            .collect::<Vec<_>>();
        let target_has_flow = entity_of
            .values()
            .any(|entity| queue.flow_nodes.contains(entity));
        if target_has_flow && entries.len() != 1 {
            eprintln!(
                "sandtable run: expected exactly one execution entry point in target {start}, found {}",
                entries.len()
            );
            return false;
        }
        queue.activated.extend(entries);

        for (from_id, to_id, connection) in &state.links {
            let (Some(&from_entity), Some(&to_entity)) =
                (entity_of.get(from_id), entity_of.get(to_id))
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
    queue.started_at = Some(std::time::Instant::now());
    commands.insert_resource(ExecutionState {
        running: true,
        error_count: 0,
        node_status: queue
            .order
            .iter()
            .map(|&entity| (entity, NodeExecStatus::Idle))
            .collect(),
        ..Default::default()
    });
    commands.insert_resource(queue);
    next_running.set(RunningState::Executing);
    true
}
