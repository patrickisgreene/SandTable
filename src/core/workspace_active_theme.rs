use bevy::prelude::*;
use smol_str::SmolStr;

#[derive(Resource, Debug, PartialEq, Clone, Hash, Eq)]
pub struct WorkspaceActiveTheme(pub Option<SmolStr>);
