use bevy::prelude::*;

use crate::editor::persistence::attempt_save;

/// Saves the current workspace to disk -- see `editor::persistence::attempt_save` for the actual
/// logic (replay onto whatever's currently on disk, conflict detection, falling back to the
/// Save-As panel when there's no path yet).
pub struct SaveWorkspace;

impl Command for SaveWorkspace {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out { attempt_save(world); }
}
