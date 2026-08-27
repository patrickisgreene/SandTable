use std::{collections::BTreeMap, time::Instant};

use bevy::{
    ecs::system::SystemState,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use snd_file::SndContents;

use crate::{
    app::{
        RunningState,
        core::{WorkspaceHandle, WorkspaceViewedGraph},
    },
    elements::NodeGraphId,
    exec::{ExecutionState, NodeExecStatus, RunQueue, compile},
    widgets::TargetKind,
};

/// The exec panel's per-row "Run" button (Phase 3) queues this against a targeted node: compiles
/// the subgraph its persisted [`TargetKind`] selects (see `EXECUTION.md` 2.1's Push/Pull
/// semantics) and hands the result to the Phase 2 scheduler (`execution::scheduler`). Rejects
/// (rather than queueing) if a run is already in progress -- see `EXECUTION.md` 2.2's "one run in
/// flight at a time".
pub struct RunTarget {
    pub node: Entity,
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
        let Some(file) = world.resource::<Assets<SndContents>>().get(&handle) else {
            warn!("RunTarget: workspace asset not loaded");
            return;
        };
        let state = match file.graph.current_revision_state(viewed) {
            Ok(state) => state,
            Err(errors) => {
                warn!("RunTarget: failed to read viewed graph's state: {errors:?}");
                return;
            },
        };

        let order = match compile(&state, start, kind) {
            Ok(order) => order,
            Err(err) => {
                let mut execution = world.resource_mut::<ExecutionState>();
                execution.error_count += 1;
                execution.latest_log = Some(format!("run not started: {err}"));
                return;
            },
        };

        let entity_map: HashMap<_, _> = {
            let mut system_state = SystemState::<Query<(Entity, &NodeGraphId)>>::new(world);
            system_state
                .get(world)
                .iter()
                .flatten()
                .map(|(entity, id)| (id.0, entity))
                .collect()
        };

        let mut queue = RunQueue::default();
        for id in &order {
            let Some(&entity) = entity_map.get(id) else {
                warn!("RunTarget: compiled node {id} has no live card, skipping it");
                continue;
            };
            queue.order.push(entity);
            queue.node_ids.insert(entity, *id);
        }
        let scheduled: HashSet<Entity> = queue.order.iter().copied().collect();

        for (from_id, to_id, connection) in &state.links {
            let (Some(&from_entity), Some(&to_entity)) =
                (entity_map.get(from_id), entity_map.get(to_id))
            else {
                continue;
            };
            if !scheduled.contains(&from_entity) || !scheduled.contains(&to_entity) {
                continue;
            }
            queue
                .inputs_wiring
                .entry(to_entity)
                .or_insert_with(BTreeMap::new)
                .insert(
                    connection.to_port.clone(),
                    (from_entity, connection.from_port.clone()),
                );
        }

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
