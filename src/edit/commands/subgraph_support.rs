use std::collections::BTreeMap;

use bevy::{
    ecs::system::SystemState,
    prelude::*,
    reflect::{GetPath, TypePath},
};
use smol_str::SmolStr;
use snd_file::{
    SndContents, SndData,
    graph::{GraphEdit, GraphEditOperations},
};

use crate::{
    app::core::{SubgraphBreadcrumbEntry, WorkspaceActiveGraph, WorkspaceHandle},
    edit::{links::Links, persistence::GraphWriter},
    elements::{NodeGraphId, variables::VariableType},
    graph::{
        NodeRegistry,
        nodes::{Subgraph, SubgraphInput, SubgraphOutput},
    },
};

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
/// under root-only nesting (the `Subgraph` card and its `SubgraphInput`/`SubgraphOutput` children
/// are never spawned as ECS entities at the same time, so no continuously-running system could
/// watch both sides anyway).
pub(super) fn resync_subgraph_ports(world: &mut World, entry: &SubgraphBreadcrumbEntry) {
    let Some(root_graph_id) = world.resource::<WorkspaceActiveGraph>().0 else {
        return;
    };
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
        let input_path = <SubgraphInput as TypePath>::type_path();
        let output_path = <SubgraphOutput as TypePath>::type_path();

        let mut desired_inputs: BTreeMap<SmolStr, VariableType> = BTreeMap::new();
        let mut desired_outputs: BTreeMap<SmolStr, VariableType> = BTreeMap::new();
        for (id, data) in &inner.nodes {
            let type_path = inner
                .node_meta
                .get(id)
                .and_then(|meta| meta.get("type_path"));
            let Some(SndData::String(type_path)) = type_path else {
                continue;
            };
            let is_input = type_path.as_str() == input_path;
            let is_output = type_path.as_str() == output_path;
            if !is_input && !is_output {
                continue;
            }
            let Some(node) = registry.get_descriptor(type_path, data) else {
                continue;
            };
            let Ok(name) = node.path::<SmolStr>("name") else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let ty = node
                .path::<VariableType>("ty")
                .ok()
                .copied()
                .unwrap_or_default();
            let target = if is_input {
                &mut desired_inputs
            } else {
                &mut desired_outputs
            };
            if target.contains_key(name) {
                warn!(
                    "Subgraph: duplicate port name {name:?} across input/output declarations, \
                     later one wins"
                );
            }
            target.insert(name.clone(), ty);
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
    let Some(mut node) =
        registry.get_descriptor(<Subgraph as TypePath>::type_path(), &current_data)
    else {
        return;
    };

    let mut changed = false;
    if let Ok(inputs) = node.path_mut::<BTreeMap<SmolStr, VariableType>>("inputs")
        && *inputs != desired_inputs
    {
        *inputs = desired_inputs;
        changed = true;
    }
    if let Ok(outputs) = node.path_mut::<BTreeMap<SmolStr, VariableType>>("outputs")
        && *outputs != desired_outputs
    {
        *outputs = desired_outputs;
        changed = true;
    }
    if !changed {
        return;
    }
    let new_data = registry.to_node_data(&*node);

    let mut ops = GraphEditOperations::new();
    ops.push(GraphEdit::AddGraphNode(entry.node, new_data));

    let mut state = SystemState::<GraphWriter>::new(world);
    if let Ok(mut writer) = state.get_mut(world) {
        writer.revise_graph(root_graph_id, ops);
    }
    state.apply(world);
}
