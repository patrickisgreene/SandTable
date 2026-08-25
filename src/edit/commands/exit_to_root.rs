use bevy::prelude::*;

use super::{
    LoadViewedGraph,
    subgraph_support::{clear_canvas, resync_subgraph_ports},
};
use crate::app::core::{SubgraphBreadcrumb, WorkspaceActiveGraph, WorkspaceViewedGraph};

/// Exits the currently-open subgraph back to the root graph: resyncs the parent `Subgraph`
/// card's cached ports from what was declared inside it (see [`resync_subgraph_ports`]), clears
/// the canvas, resets [`WorkspaceViewedGraph`]/[`SubgraphBreadcrumb`], and reloads. No-ops if
/// already at the root.
pub struct ExitToRoot;

impl Command for ExitToRoot {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let Some(entry) = world.resource::<SubgraphBreadcrumb>().0.clone() else {
            return;
        };

        resync_subgraph_ports(world, &entry);
        clear_canvas(world);

        world.resource_mut::<WorkspaceViewedGraph>().0 = world.resource::<WorkspaceActiveGraph>().0;
        world.resource_mut::<SubgraphBreadcrumb>().0 = None;

        LoadViewedGraph.apply(world);
    }
}
