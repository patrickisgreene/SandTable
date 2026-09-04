use bevy::{ecs::system::SystemState, prelude::*};
use smol_str::SmolStr;
use snd_app::{
    RunningState,
    core::{
        SubgraphBreadcrumb, SubgraphBreadcrumbEntry, WorkspaceActiveGraph, WorkspaceHandle,
        WorkspaceViewedGraph,
    },
};
use snd_file::{
    RawValue, SndContents,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath, node_meta_string};

use super::{LoadViewedGraph, subgraph_support::clear_canvas};

/// Enters `node`'s (a `Subgraph` card entity) nested graph: clears the canvas, points
/// [`WorkspaceViewedGraph`]/[`SubgraphBreadcrumb`] at it, and reloads. No-ops (with a `warn!`) if
/// if `node` has no `subgraph_id` property yet, or if entering it would revisit a graph already in
/// the current nesting path. Also a
/// no-op outside `RunningState::Edit`: `clear_canvas` despawns every currently-spawned card,
/// which would pull the `Entity`s a live run's `RunQueue`/`ExecutionState` are still tracking out
/// from under it.
pub struct EnterSubgraph {
    pub node:   Entity,
    pub region: Option<SmolStr>,
}

impl Command for EnterSubgraph {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if !world.resource::<State<RunningState>>().get().is_edit() {
            return;
        }
        let Some(&NodeGraphId(root_node_id)) = world.get::<NodeGraphId>(self.node) else {
            return;
        };
        let Some(type_path) = world.get::<NodeTypePath>(self.node).cloned() else {
            return;
        };
        let Some(properties) = world.get::<NodeProperties>(self.node).cloned() else {
            return;
        };

        let (subgraph_id, fallback_label, region_interface) = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            let fallback = registry
                .get_descriptor(&type_path.0, &properties.0)
                .map(|node| node.label().to_string())
                .unwrap_or_else(|| "Subgraph".into());
            let (graph, interface) = if let Some(region) = self.region.as_deref() {
                let regions = registry.get_owned_graph_regions(&type_path.0, &properties.0);
                let graph = regions
                    .as_ref()
                    .and_then(|node| node.regions().get(region).copied().flatten());
                let interface = regions.and_then(|node| node.region_interface(region));
                (graph, interface)
            } else {
                (
                    registry
                        .get_descriptor(&type_path.0, &properties.0)
                        .and_then(|_| registry.get_subgraph(&type_path.0, &properties.0))
                        .and_then(|node| node.graph_id()),
                    None,
                )
            };
            (graph, fallback, interface)
        };
        let Some(subgraph_id) = subgraph_id else {
            warn!("EnterSubgraph: card has no requested child graph id yet");
            return;
        };

        let Some(parent_graph_id) = world.resource::<WorkspaceViewedGraph>().0 else {
            return;
        };
        let creates_cycle = world.resource::<WorkspaceActiveGraph>().0 == Some(subgraph_id)
            || world
                .resource::<SubgraphBreadcrumb>()
                .0
                .iter()
                .any(|entry| entry.subgraph_id == subgraph_id);
        if creates_cycle {
            warn!("EnterSubgraph: nesting cycle targeting graph {subgraph_id}");
            return;
        }

        if let (Some(region), Some(interface)) = (self.region.as_deref(), region_interface) {
            sync_owned_region_boundaries(world, subgraph_id, region, interface);
        }

        let label = {
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            world
                .resource::<WorkspaceViewedGraph>()
                .0
                .and_then(|viewed| {
                    let file = world.resource::<Assets<SndContents>>().get(&handle)?;
                    file.graph.current_revision_state(viewed).ok()
                })
                .and_then(|state| node_meta_string(state.node_meta.get(&root_node_id), "name"))
                .filter(|name| !name.is_empty())
                .unwrap_or(fallback_label)
        };
        let label = self
            .region
            .as_deref()
            .map(|region| format!("{label} / {}", title_case(region)))
            .unwrap_or(label);

        clear_canvas(world);

        world
            .resource_mut::<SubgraphBreadcrumb>()
            .0
            .push(SubgraphBreadcrumbEntry {
                node: root_node_id,
                parent_graph_id,
                subgraph_id,
                region: self.region.clone(),
                label,
            });
        world.resource_mut::<WorkspaceViewedGraph>().0 = Some(subgraph_id);

        LoadViewedGraph.apply(world);
    }
}

fn sync_owned_region_boundaries(
    world: &mut World,
    graph_id: snd_file::GraphNodeId,
    region: &str,
    interface: std::collections::BTreeMap<SmolStr, SmolStr>,
) {
    let handle = world.resource::<WorkspaceHandle>().0.clone();
    let updates = {
        let mut state = SystemState::<(NodeRegistry, Res<Assets<SndContents>>)>::new(world);
        let (registry, files) = state.get(world).unwrap();
        let Some(file) = files.get(&handle) else {
            return;
        };
        let Ok(graph) = file.graph.current_revision_state(graph_id) else {
            return;
        };
        graph
            .nodes
            .iter()
            .filter_map(|(node_id, data)| {
                let type_path = graph
                    .node_meta
                    .get(node_id)?
                    .get("type_path")
                    .and_then(RawValue::as_str)?;
                let mut boundary = registry.get_owned_region_boundary(type_path, data)?;
                if boundary.region() != region {
                    return None;
                }
                boundary.set_interface(interface.clone());
                let updated = registry.to_node_data(boundary.as_node_spec());
                (updated != *data).then_some((*node_id, updated))
            })
            .collect::<Vec<_>>()
    };
    if updates.is_empty() {
        return;
    }
    let mut contents = world.resource_mut::<Assets<SndContents>>();
    let Some(mut file) = contents.get_mut(&handle) else {
        return;
    };
    let mut ops = GraphEditOperations::new();
    for (node_id, data) in updates {
        ops.push(GraphEdit::AddGraphNode(node_id, data));
    }
    let checksum = file.graph.checksum();
    if let Err(errors) = file.graph.revise(graph_id, checksum, ops) {
        warn!("EnterSubgraph: could not synchronize owned-region boundaries: {errors:?}");
    }
}

fn title_case(value: &str) -> String {
    let mut characters = value.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}
