use bevy::prelude::*;

use std::path::PathBuf;

#[derive(Resource, PartialEq, Clone, Deref, DerefMut)]
pub struct WorkspacePath(pub PathBuf);