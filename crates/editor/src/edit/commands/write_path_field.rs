use std::path::PathBuf;

use bevy::{
    prelude::*,
    text::{EditableText, TextEdit},
};

/// Writes `path` into `field`'s `EditableText` -- a file picker's confirmed pick, landing in a
/// `PathWidget`'s own text input. Selects the existing content first so the insert replaces it
/// wholesale, the same way a user selecting-all-then-typing would. Rides the same
/// `sync_text_property` change-detection pipeline manual typing already goes through -- no
/// separate property-sync step needed here.
pub struct WritePathField {
    pub field: Entity,
    pub path:  PathBuf,
}

impl Command for WritePathField {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        if let Some(mut text) = world.get_mut::<EditableText>(self.field) {
            text.queue_edit(TextEdit::SelectAll);
            text.queue_edit(TextEdit::Insert(
                self.path.to_string_lossy().into_owned().into(),
            ));
        }
    }
}
