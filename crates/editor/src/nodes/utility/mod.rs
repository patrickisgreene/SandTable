mod text_note;

use bevy::prelude::*;
pub use text_note::*;

pub struct UtilityNodesPlugin;

impl Plugin for UtilityNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<TextNote>();
        app.add_systems(
            Update,
            (seed_note_text, sync_note_text.after(seed_note_text)),
        );
    }
}
