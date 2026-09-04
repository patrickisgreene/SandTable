use std::path::PathBuf;

use bevy::prelude::*;

/// Replaces the loaded workspace with the one at `path` -- the terminal step of File > Open,
/// reached once any unsaved-changes confirmation has already been resolved.
///
/// Stubbed for now: swapping the loaded workspace in place needs either relaunching the app as a
/// new process, or a full teardown of everything the `Populate`/`Present` load stages spawned
/// plus making the asset source's root directory (fixed at `Plugin::build` time, see
/// `crates/file/src/asset/mod.rs`) dynamically repointable. Both are future work -- everything
/// upstream of this command (the picker, the unsaved-changes flow) is fully wired already, so
/// only this `apply` body needs to change once one of those is built.
pub struct OpenWorkspace {
    pub path: PathBuf,
}

impl Command for OpenWorkspace {
    type Out = ();

    fn apply(self, _world: &mut World) -> Self::Out {
        info!(
            "OpenWorkspace: picked {:?} (not yet implemented)",
            self.path
        );
    }
}
