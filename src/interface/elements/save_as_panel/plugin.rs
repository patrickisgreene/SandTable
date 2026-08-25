use bevy::prelude::*;

pub struct SaveAsPanelPlugin;

impl Plugin for SaveAsPanelPlugin {
    fn build(&self, _app: &mut App) {
        // Dismissal/confirm are observers attached at spawn time (see `cancel_save_as`/
        // `confirm_save_as`); nothing needs registering here.
    }
}
