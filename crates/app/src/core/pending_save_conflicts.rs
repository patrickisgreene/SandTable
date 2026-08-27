use bevy::prelude::*;
use snd_file::{SndConflictResolutions, SndSaveConflicts};

/// The active conflict-resolution session, if a save attempt is currently blocked on one --
/// `None` otherwise. Watched by `widgets::conflict_panel` to show/hide/rebuild the conflicts
/// panel, and read by `editor::persistence::attempt_save` to know which resolutions have already
/// been chosen on a retry.
#[derive(Resource, Debug, Default)]
pub struct PendingSaveConflicts(pub Option<PendingConflictSession>);

/// `conflicts` is the most recent set reported by `SndFileWriter::save` -- rows the user hasn't
/// resolved yet. `resolutions` accumulates their picks (`ResolveSaveConflict`) across possibly
/// several panel interactions; once every conflicting instance has one, the next save attempt is
/// expected to either succeed or (if a third writer touched something in the meantime) come back
/// with a fresh, hopefully smaller, `conflicts` set.
#[derive(Debug)]
pub struct PendingConflictSession {
    pub conflicts:   SndSaveConflicts,
    pub resolutions: SndConflictResolutions,
}
