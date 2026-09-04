use bevy::{ecs::system::SystemState, prelude::*};
use snd_app::core::WorkspaceHandle;
use snd_file::{
    GraphNodeId, RawValue, SndContents,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath};

use crate::edit::{
    links::Links,
    persistence::{GraphWriter, resolve_graph_id},
};

/// Despawns `node` (a card entity) outright. Any link touching one of its ports is pruned
/// automatically the next frame by `editor::links::systems::sync_links_view` (it already drops
/// links whose endpoint entity no longer exists) -- but the CRDT side needs those unlinks (and
/// the node removal itself) recorded explicitly, and has to happen here, before despawn, while
/// the ports' `ChildOf` ancestry is still intact for `resolve_graph_id` to walk.
pub struct DeleteNode {
    pub node: Entity,
}

impl Command for DeleteNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let Some(&NodeGraphId(graph_id)) = world.get::<NodeGraphId>(self.node) else {
            if let Ok(entity) = world.get_entity_mut(self.node) {
                entity.despawn();
            }
            return;
        };

        // Capture the owned nested graph before despawning the card so its entire descendant tree
        // can be reclaimed after the parent edit is persisted.
        let orphaned_subgraphs =
            world
                .get::<NodeProperties>(self.node)
                .cloned()
                .and_then(|properties| {
                    let type_path = world.get::<NodeTypePath>(self.node)?.0.clone();
                    let mut state = SystemState::<NodeRegistry>::new(world);
                    let registry = state.get(world).unwrap();
                    let mut graphs = registry
                        .get_subgraph(&type_path, &properties.0)
                        .and_then(|node| node.graph_id())
                        .into_iter()
                        .collect::<Vec<_>>();
                    if let Some(regions) =
                        registry.get_owned_graph_regions(&type_path, &properties.0)
                    {
                        graphs.extend(regions.regions().into_values().flatten());
                    }
                    Some(graphs)
                });

        let mut ops = GraphEditOperations::new();
        {
            let mut state =
                SystemState::<(Query<&ChildOf>, Query<&NodeGraphId>, Res<Links>)>::new(world);
            if let Ok((parents, graph_ids, links)) = state.get(world) {
                for link in links.0.iter() {
                    let from_id = resolve_graph_id(link.from, &parents, &graph_ids);
                    let to_id = resolve_graph_id(link.to, &parents, &graph_ids);
                    if from_id != Some(graph_id) && to_id != Some(graph_id) {
                        continue;
                    }
                    if let (Some(a), Some(b)) = (from_id, to_id) {
                        ops.push(GraphEdit::UnlinkGraphNodes(a, b));
                    }
                }
            }
        }
        ops.push(GraphEdit::RemoveGraphNode(graph_id));

        if let Ok(entity) = world.get_entity_mut(self.node) {
            entity.despawn();
        }

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut state) = state.get_mut(world) {
            state.revise(ops);
        }
        state.apply(world);

        if let Some(orphaned_subgraphs) = orphaned_subgraphs {
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            let descendants = {
                let mut state = SystemState::<(NodeRegistry, Res<Assets<SndContents>>)>::new(world);
                let (registry, files) = state.get(world).unwrap();
                let mut graphs = Vec::new();
                let mut visited = bevy::platform::collections::HashSet::new();
                if let Some(file) = files.get(&handle) {
                    for subgraph_id in orphaned_subgraphs {
                        collect_owned_subgraphs(
                            file,
                            &registry,
                            subgraph_id,
                            &mut visited,
                            &mut graphs,
                        );
                    }
                }
                graphs
            };
            if let Some(mut file) = world.resource_mut::<Assets<SndContents>>().get_mut(&handle) {
                for graph in descendants {
                    file.graph.remove(&graph);
                }
            }
        }
    }
}

fn collect_owned_subgraphs(
    file: &SndContents,
    registry: &NodeRegistry<'_>,
    graph_id: GraphNodeId,
    visited: &mut bevy::platform::collections::HashSet<GraphNodeId>,
    output: &mut Vec<GraphNodeId>,
) {
    if !visited.insert(graph_id) {
        return;
    }
    if let Ok(state) = file.graph.current_revision_state(graph_id) {
        for (node_id, data) in &state.nodes {
            let Some(type_path) = state
                .node_meta
                .get(node_id)
                .and_then(|meta| meta.get("type_path"))
                .and_then(RawValue::as_str)
            else {
                continue;
            };
            if let Some(child) = registry
                .get_subgraph(type_path, data)
                .and_then(|node| node.graph_id())
            {
                collect_owned_subgraphs(file, registry, child, visited, output);
            }
            if let Some(regions) = registry.get_owned_graph_regions(type_path, data) {
                for child in regions.regions().into_values().flatten() {
                    collect_owned_subgraphs(file, registry, child, visited, output);
                }
            }
        }
    }
    output.push(graph_id);
}
