use std::collections::BTreeMap;

use bevy::{ecs::system::SystemState, prelude::*};
use smol_str::SmolStr;
use snd_app::core::{SubgraphBreadcrumbEntry, WorkspaceHandle};
use snd_file::{
    RawValue, SndContents,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeGraphId, NodeRegistry, SubgraphBoundaryDirection};

use crate::edit::{links::Links, persistence::GraphWriter};

/// Despawns every currently-spawned card and clears `Links` -- shared first step of both
/// `EnterSubgraph` and `ExitToRoot`. No such "reset the canvas" operation exists elsewhere: every
/// other load path (`LoadViewedGraph` at startup) only ever runs once against an empty canvas.
pub(super) fn clear_canvas(world: &mut World) {
    let cards: Vec<Entity> = world
        .query_filtered::<Entity, With<NodeGraphId>>()
        .iter(world)
        .collect();
    for card in cards {
        world.entity_mut(card).despawn();
    }
    world.resource_mut::<Links>().0.clear();
}

/// Recomputes `entry`'s `Subgraph` card's cached `inputs`/`outputs` fields (in the root graph)
/// from its nested graph's current `SubgraphInput`/`SubgraphOutput` declarations, writing back
/// only if changed. A pure CRDT-level operation -- the `Subgraph` card itself isn't spawned as an
/// ECS entity while its subgraph is being viewed (entering a subgraph despawns the whole parent
/// canvas, `Subgraph` card included), so there's no live card to update in place. Called once,
/// synchronously, from `ExitToRoot`, right before it reloads the root graph and that card becomes
/// visible again -- since the CRDT itself stays current continuously as the user edits inside the
/// subgraph, resyncing at exactly that moment means the card's displayed ports are never stale at
/// any point the user can actually see them, which is equivalent to "live" from their perspective
/// at any nesting depth (the `Subgraph` card and its `SubgraphInput`/`SubgraphOutput` children
/// are never spawned as ECS entities at the same time, so no continuously-running system could
/// watch both sides anyway).
pub(super) fn resync_subgraph_ports(world: &mut World, entry: &SubgraphBreadcrumbEntry) {
    let root_graph_id = entry.parent_graph_id;
    let handle = world.resource::<WorkspaceHandle>().0.clone();
    let mut registry_state = SystemState::<NodeRegistry>::new(world);

    let (desired_inputs, desired_outputs, current_data) = {
        let registry = registry_state.get(world).unwrap();
        let Some(file) = world.resource::<Assets<SndContents>>().get(&handle) else {
            return;
        };

        let Ok(inner) = file.graph.current_revision_state(entry.subgraph_id) else {
            return;
        };
        let mut desired_inputs: BTreeMap<SmolStr, SmolStr> = BTreeMap::new();
        let mut desired_outputs: BTreeMap<SmolStr, SmolStr> = BTreeMap::new();
        for (id, data) in &inner.nodes {
            let type_path = inner
                .node_meta
                .get(id)
                .and_then(|meta| meta.get("type_path"));
            let Some(type_path) = type_path.and_then(RawValue::as_str) else {
                continue;
            };
            let Some(boundary) = registry.get_subgraph_boundary(type_path, data) else {
                continue;
            };
            let name = boundary.boundary_name();
            if name.is_empty() {
                continue;
            }
            let target = match boundary.boundary_direction() {
                SubgraphBoundaryDirection::Input => &mut desired_inputs,
                SubgraphBoundaryDirection::Output => &mut desired_outputs,
            };
            if target.contains_key(name) {
                warn!(
                    "Subgraph: duplicate port name {name:?} across input/output declarations, \
                     later one wins"
                );
            }
            target.insert(name.clone(), boundary.boundary_type());
        }

        let Ok(root) = file.graph.current_revision_state(root_graph_id) else {
            return;
        };
        let Some(current_data) = root.nodes.get(&entry.node) else {
            return;
        };
        (desired_inputs, desired_outputs, current_data.clone())
    };

    let registry = registry_state.get(world).unwrap();
    let Some(root) = world
        .resource::<Assets<SndContents>>()
        .get(&handle)
        .and_then(|file| file.graph.current_revision_state(root_graph_id).ok())
    else {
        return;
    };
    let Some(type_path) = root
        .node_meta
        .get(&entry.node)
        .and_then(|meta| meta.get("type_path"))
        .and_then(RawValue::as_str)
    else {
        return;
    };
    let Some(mut node) = registry.get_subgraph(type_path, &current_data) else {
        return;
    };
    if node.interface() == (desired_inputs.clone(), desired_outputs.clone()) {
        return;
    }
    node.set_interface(desired_inputs, desired_outputs);
    let new_data = registry.to_node_data(node.as_node_spec());

    let mut ops = GraphEditOperations::new();
    ops.push(GraphEdit::AddGraphNode(entry.node, new_data));

    let mut state = SystemState::<GraphWriter>::new(world);
    if let Ok(mut writer) = state.get_mut(world) {
        writer.revise_graph(root_graph_id, ops);
    }
    state.apply(world);
}
