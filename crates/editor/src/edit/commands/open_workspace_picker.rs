use bevy::prelude::*;
use snd_app::CliArgs;

use crate::{edit::open_file_picker, widgets::DialogActionKind};

const SND_EXTENSION: &[&str] = &["snd"];

/// File > Open's entry point: opens the file picker rooted at the workspace directory, filtered
/// to `.snd` files, with a confirmed pick replacing the loaded workspace.
pub struct OpenWorkspacePicker;

impl Command for OpenWorkspacePicker {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let dir = world.resource::<CliArgs>().workspace_dir();
        open_file_picker(
            world,
            dir,
            DialogActionKind::OpenWorkspace,
            "Open",
            Some(SND_EXTENSION),
        );
    }
}
