use bevy::{ecs::system::SystemState, prelude::*, reflect::GetPath};
use snd_file::{GraphNodeId, SndContents};

use super::{LoadViewedGraph, subgraph_support::clear_canvas};
use crate::{
    app::{
        RunningState,
        core::{
            SubgraphBreadcrumb, SubgraphBreadcrumbEntry, WorkspaceActiveGraph, WorkspaceHandle,
            WorkspaceViewedGraph,
        },
    },
    graph::{NodeRegistry, node_meta_string},
    interface::elements::{NodeGraphId, NodeProperties, NodeTypePath},
};

/// Enters `node`'s (a `Subgraph` card entity) nested graph: clears the canvas, points
/// [`WorkspaceViewedGraph`]/[`SubgraphBreadcrumb`] at it, and reloads. No-ops (with a `warn!`) if
/// already inside a subgraph -- nesting is root-only -- or if `node` has no `subgraph_id` property
/// yet (shouldn't happen: `AddNode` mints one synchronously when the card is created). Also a
/// no-op outside `RunningState::Edit`: `clear_canvas` despawns every currently-spawned card,
/// which would pull the `Entity`s a live run's `RunQueue`/`ExecutionState` are still tracking out
/// from under it.
pub struct EnterSubgraph {
    pub node: Entity,
}

impl Command for EnterSubgraph {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if !world.resource::<State<RunningState>>().get().is_edit() {
            return;
        }
        if world.resource::<WorkspaceViewedGraph>().0 != world.resource::<WorkspaceActiveGraph>().0
        {
            warn!("EnterSubgraph: already inside a subgraph, ignoring (nesting is root-only)");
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

        let subgraph_id = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            registry
                .get_descriptor(&type_path.0, &properties.0)
                .and_then(|node| {
                    node.path::<Option<GraphNodeId>>("subgraph_id")
                        .ok()
                        .copied()
                })
                .flatten()
        };
        let Some(subgraph_id) = subgraph_id else {
            warn!("EnterSubgraph: card has no subgraph_id yet");
            return;
        };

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
                .unwrap_or_else(|| "Subgraph".to_string())
        };

        clear_canvas(world);

        world.resource_mut::<SubgraphBreadcrumb>().0 = Some(SubgraphBreadcrumbEntry {
            node: root_node_id,
            subgraph_id,
            label,
        });
        world.resource_mut::<WorkspaceViewedGraph>().0 = Some(subgraph_id);

        LoadViewedGraph.apply(world);
    }
}
