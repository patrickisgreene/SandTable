use bevy::prelude::*;
use snd_file::GraphNodeId;

#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
pub struct WorkspaceActiveProfile(pub Option<GraphNodeId>);
