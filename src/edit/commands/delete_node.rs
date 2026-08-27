use bevy::{
    ecs::system::SystemState,
    prelude::*,
    reflect::{GetPath, TypePath},
};
use snd_file::{
    GraphNodeId, SndContents,
    graph::{GraphEdit, GraphEditOperations},
};

use crate::{
    app::core::WorkspaceHandle,
    edit::{
        links::Links,
        persistence::{GraphWriter, resolve_graph_id},
    },
    graph::{NodeRegistry, nodes::Subgraph},
    interface::elements::{NodeGraphId, NodeProperties, NodeTypePath},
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

        // If this is a `Subgraph` node, its nested graph's own CRDT entry has no other owner --
        // capture its id (before despawn, while the card's components are still readable) so it
        // can be cleaned up below instead of orphaning forever. Root-only nesting means this can
        // never recurse (a subgraph can't itself contain a `Subgraph` node).
        let is_subgraph = world
            .get::<NodeTypePath>(self.node)
            .is_some_and(|type_path| type_path.0.as_str() == <Subgraph as TypePath>::type_path());
        let orphaned_subgraph = is_subgraph
            .then(|| world.get::<NodeProperties>(self.node).cloned())
            .flatten()
            .and_then(|properties| {
                let mut state = SystemState::<NodeRegistry>::new(world);
                let registry = state.get(world).unwrap();
                registry
                    .get_descriptor(<Subgraph as TypePath>::type_path(), &properties.0)
                    .and_then(|node| {
                        node.path::<Option<GraphNodeId>>("subgraph_id")
                            .ok()
                            .copied()
                    })
                    .flatten()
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

        if let Some(subgraph_id) = orphaned_subgraph {
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            if let Some(mut file) = world.resource_mut::<Assets<SndContents>>().get_mut(&handle) {
                file.graph.remove(&subgraph_id);
            }
        }
    }
}
