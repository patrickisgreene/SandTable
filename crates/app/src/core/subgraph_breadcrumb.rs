use bevy::prelude::*;
use snd_file::GraphNodeId;

/// One entry deep, matching the app's root-only subgraph nesting: `None` while viewing the root
/// graph; `Some` while viewing a subgraph, entered from the `Subgraph` node card identified by
/// `node` (itself a node in the root graph, never a subgraph -- subgraphs can't contain their own
/// `Subgraph` nodes).
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct SubgraphBreadcrumb(pub Option<SubgraphBreadcrumbEntry>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubgraphBreadcrumbEntry {
    /// The `Subgraph` node's own id in the root graph -- where `resync_subgraph_ports` writes
    /// the recomputed port cache back to on exit.
    pub node:        GraphNodeId,
    /// The nested graph's own id -- what `WorkspaceViewedGraph` is set to while this entry is
    /// active.
    pub subgraph_id: GraphNodeId,
    /// Snapshot of the `Subgraph` card's `name` property at entry time, for the breadcrumb label.
    pub label:       String,
}
