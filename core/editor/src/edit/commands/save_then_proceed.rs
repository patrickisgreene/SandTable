use bevy::prelude::*;
use snd_app::core::WorkspacePath;

use crate::{
    edit::persistence::{attempt_save_unchecked, open_save_as_panel_with, proceed_after_save},
    widgets::{DialogActionKind, PendingAction},
};

/// The unsaved-changes dialog's Save button: saves to the existing `WorkspacePath` if there is
/// one, otherwise falls into Save As -- carrying `pending` forward as that dialog's own
/// continuation, so it still gets chained once the Save-As save lands clean.
pub struct SaveThenProceed {
    pub pending: PendingAction,
}

impl Command for SaveThenProceed {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if world.get_resource::<WorkspacePath>().is_none() {
            open_save_as_panel_with(world, DialogActionKind::Proceed(Some(self.pending)));
            return;
        }
        let saved_clean = attempt_save_unchecked(world);
        proceed_after_save(world, self.pending, saved_clean);
    }
}
