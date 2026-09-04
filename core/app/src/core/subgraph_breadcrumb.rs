use bevy::prelude::*;
use snd_file::GraphNodeId;

/// The path from the root graph to the currently viewed nested graph.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct SubgraphBreadcrumb(pub Vec<SubgraphBreadcrumbEntry>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubgraphBreadcrumbEntry {
    /// The `Subgraph` node's own id in its immediate parent graph.
    pub node:            GraphNodeId,
    /// The graph containing `node`.
    pub parent_graph_id: GraphNodeId,
    /// The nested graph's own id -- what `WorkspaceViewedGraph` is set to while this entry is
    /// active.
    pub subgraph_id:     GraphNodeId,
    /// Stable owned-region key when this entry represents structured control flow rather than a
    /// reusable `Subgraph` node.
    pub region:          Option<smol_str::SmolStr>,
    /// Snapshot of the `Subgraph` card's `name` property at entry time, for the breadcrumb label.
    pub label:           String,
}
