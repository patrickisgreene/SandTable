use bevy::prelude::*;

use crate::{edit::open_unsaved_changes_dialog as open_dialog, widgets::PendingAction};

/// The file picker's own fallback when an `OpenWorkspace` pick can't proceed without confirming
/// unsaved changes first.
pub struct OpenUnsavedChangesDialog {
    pub pending: PendingAction,
}

impl Command for OpenUnsavedChangesDialog {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out { open_dialog(world, self.pending); }
}
