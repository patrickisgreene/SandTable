use bevy::prelude::*;
use smol_str::SmolStr;
use sndfile::graph::GraphId;

use crate::core::WorkspaceRef;

#[derive(Component)]
pub struct WorkspaceExecution {
    pub id:        GraphId,
    pub label:     SmolStr,
    pub reference: WorkspaceRef,
}
