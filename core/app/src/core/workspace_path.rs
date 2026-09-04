use std::path::PathBuf;

use bevy::prelude::*;

#[derive(Resource, Debug, Hash, Eq, PartialEq, Clone, Deref, DerefMut)]
pub struct WorkspacePath(pub PathBuf);
