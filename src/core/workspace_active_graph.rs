use bevy::prelude::*;
use sndfile::GraphNodeId;

#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
pub struct WorkspaceActiveGraph(pub Option<GraphNodeId>);
