use std::path::PathBuf;

use bevy::prelude::*;

use crate::{core::WorkspacePath, editor::persistence::attempt_save};

/// Points the workspace at `path` (a brand-new never-saved workspace, or a deliberate Save As
/// onto a different file) and immediately attempts to save to it.
pub struct SaveWorkspaceAs {
    pub path: PathBuf,
}

impl Command for SaveWorkspaceAs {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        println!("{:?}", self.path);
        world.insert_resource(WorkspacePath(self.path));
        attempt_save(world);
    }
}
