use bevy::prelude::*;

pub struct FilePickerPlugin;

impl Plugin for FilePickerPlugin {
    fn build(&self, _app: &mut App) {
        // Dismissal/confirm are observers attached at spawn time (see `cancel_file_picker_*`/
        // `confirm_file_picker`); nothing needs registering here.
    }
}
