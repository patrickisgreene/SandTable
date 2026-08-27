use bevy::prelude::*;
use snd_file::GraphNodeId;

/// The file's root graph -- set once at load time from `properties["active_graph"]` and never
/// mutated again. See [`super::WorkspaceViewedGraph`] for the graph actually spawned on the
/// canvas right now, which changes as the user enters/exits a subgraph.
#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq, Deref, DerefMut)]
pub struct WorkspaceActiveGraph(pub Option<GraphNodeId>);
