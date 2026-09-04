use bevy::prelude::*;
use snd_file::GraphNodeId;

/// Which graph is currently spawned on the editor canvas -- the file's root graph normally, or a
/// deepest subgraph's id while [`super::SubgraphBreadcrumb`] is non-empty. [`crate::editor::persistence::GraphWriter`]
/// and `LoadViewedGraph` read this instead of [`super::WorkspaceActiveGraph`], which stays fixed
/// to the file's root graph for the whole session. Set alongside `WorkspaceActiveGraph` at load
/// time, then mutated only by `EnterSubgraph`/`ExitToRoot`.
#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
pub struct WorkspaceViewedGraph(pub Option<GraphNodeId>);
