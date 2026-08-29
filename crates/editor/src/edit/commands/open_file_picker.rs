use std::path::PathBuf;

use bevy::prelude::*;

use crate::{edit::open_file_picker as open_picker, widgets::DialogActionKind};

/// Opens the file picker rooted at `dir`. Used both by [`super::OpenWorkspacePicker`] and
/// directly by a `PathWidget`'s edit button.
pub struct OpenFilePicker {
    pub dir:           PathBuf,
    pub action:        DialogActionKind,
    pub confirm_label: &'static str,
    pub extensions:    Option<&'static [&'static str]>,
}

impl Command for OpenFilePicker {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        open_picker(
            world,
            self.dir,
            self.action,
            self.confirm_label,
            self.extensions,
        );
    }
}
