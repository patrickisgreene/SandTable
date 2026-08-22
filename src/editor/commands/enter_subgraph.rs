use bevy::prelude::*;
use sndfile::SndData;

use super::{LoadViewedGraph, subgraph_support::clear_canvas};
use crate::{
    core::{
        SubgraphBreadcrumb, SubgraphBreadcrumbEntry, WorkspaceActiveGraph, WorkspaceViewedGraph,
    },
    widgets::{NodeGraphId, NodeProperties},
};

/// Enters `node`'s (a `Subgraph` card entity) nested graph: clears the canvas, points
/// [`WorkspaceViewedGraph`]/[`SubgraphBreadcrumb`] at it, and reloads. No-ops (with a `warn!`) if
/// already inside a subgraph -- nesting is root-only -- or if `node` has no `subgraph_id` property
/// yet (shouldn't happen: `AddNode` mints one synchronously when the card is created).
pub struct EnterSubgraph {
    pub node: Entity,
}

impl Command for EnterSubgraph {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if world.resource::<WorkspaceViewedGraph>().0 != world.resource::<WorkspaceActiveGraph>().0
        {
            warn!("EnterSubgraph: already inside a subgraph, ignoring (nesting is root-only)");
            return;
        }
        let Some(&NodeGraphId(root_node_id)) = world.get::<NodeGraphId>(self.node) else {
            return;
        };
        let Some(properties) = world.get::<NodeProperties>(self.node) else {
            return;
        };
        let Some(SndData::Uuid(subgraph_id)) = properties.0.get("subgraph_id") else {
            warn!("EnterSubgraph: card has no subgraph_id yet");
            return;
        };
        let subgraph_id = *subgraph_id;
        let label = match properties.0.get("name") {
            Some(SndData::String(name)) if !name.is_empty() => name.clone(),
            _ => "Subgraph".to_string(),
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
