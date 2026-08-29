use bevy::prelude::*;

pub struct UnsavedChangesDialogPlugin;

impl Plugin for UnsavedChangesDialogPlugin {
    fn build(&self, _app: &mut App) {
        // Dismissal/discard/save are observers attached at spawn time (see
        // `cancel_unsaved_changes_*`/`discard_unsaved_changes`/`save_unsaved_changes`); nothing
        // needs registering here.
    }
}
