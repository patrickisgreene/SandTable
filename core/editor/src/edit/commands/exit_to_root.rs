use bevy::prelude::*;
use snd_app::{
    RunningState,
    core::{SubgraphBreadcrumb, WorkspaceActiveGraph, WorkspaceViewedGraph},
};

use super::{
    LoadViewedGraph,
    subgraph_support::{clear_canvas, resync_subgraph_ports},
};

/// Exits the currently-open subgraph back to the root graph: resyncs the parent `Subgraph`
/// card's cached ports from what was declared inside it (see [`resync_subgraph_ports`]), clears
/// the canvas, resets [`WorkspaceViewedGraph`]/[`SubgraphBreadcrumb`], and reloads. No-ops if
/// already at the root, or outside `RunningState::Edit` -- see `EnterSubgraph`'s own doc comment
/// for why `clear_canvas` isn't safe to run during a live/traced run. `EditorCommand::ExitToRoot`
/// defaults to Escape, which -- unlike most editor keybindings -- isn't otherwise gated, so this
/// guard is the only thing standing between a run in progress and a canvas clear.
pub struct ExitToRoot {
    pub all: bool,
}

impl Command for ExitToRoot {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if !world.resource::<State<RunningState>>().get().is_edit() {
            return;
        }
        let entries = world.resource::<SubgraphBreadcrumb>().0.clone();
        if entries.is_empty() {
            return;
        }

        let exiting = if self.all {
            entries.as_slice()
        } else {
            &entries[entries.len() - 1..]
        };
        for entry in exiting.iter().rev() {
            resync_subgraph_ports(world, entry);
        }
        clear_canvas(world);

        if self.all {
            world.resource_mut::<WorkspaceViewedGraph>().0 =
                world.resource::<WorkspaceActiveGraph>().0;
            world.resource_mut::<SubgraphBreadcrumb>().0.clear();
        } else {
            let parent = entries.last().map(|entry| entry.parent_graph_id);
            world.resource_mut::<WorkspaceViewedGraph>().0 = parent;
            world.resource_mut::<SubgraphBreadcrumb>().0.pop();
        }

        LoadViewedGraph.apply(world);
    }
}
