use std::path::PathBuf;

use bevy::prelude::*;
use snd_app::{RunningState, core::WorkspacePath};

use crate::{
    edit::persistence::{attempt_save_unchecked, proceed_after_save},
    widgets::PendingAction,
};

/// Points the workspace at `path` and immediately saves to it -- Save As's confirm action.
/// Combines "set the path" and "save" into one atomic step so `pending` (if any) can be decided
/// from the save's own outcome, computed synchronously right here, rather than re-reading
/// `WorkspaceDirty` afterward (which wouldn't reflect this save at all while still inside a
/// `Dialog` state -- see `attempt_save_unchecked`'s own doc comment).
pub struct FinishSaveAs {
    pub path:    PathBuf,
    pub pending: Option<PendingAction>,
}

impl Command for FinishSaveAs {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        world.insert_resource(WorkspacePath(self.path));
        let saved_clean = attempt_save_unchecked(world);
        match self.pending {
            Some(pending) => proceed_after_save(world, pending, saved_clean),
            None => {
                world
                    .resource_mut::<NextState<RunningState>>()
                    .set(RunningState::Edit);
            },
        }
    }
}
