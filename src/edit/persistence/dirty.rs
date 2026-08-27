use bevy::prelude::*;
use snd_file::{SndContents, SndStoreChecksums};

use crate::app::core::{WorkspaceDirty, WorkspaceHandle, WorkspaceSaveBaseline};

/// Keeps [`WorkspaceDirty`] in sync with whether the loaded workspace asset's per-store
/// checksums still match [`WorkspaceSaveBaseline`] -- the point it was last known to agree with
/// disk (load, or the last successful save).
///
/// Deliberately a direct comparison rather than watching `AssetEvent<SndContents>::Modified`:
/// after a save, the app has to overwrite `Assets<SndContents>` with the merged contents that
/// actually landed on disk (see `save_workspace`'s doc comment for why -- replaying local changes
/// mints new revision ids/timestamps even on a clean save, so the in-memory copy is never
/// byte-identical to `local` afterwards). That overwrite itself fires `Modified`, which would
/// immediately flip this back to dirty right after a successful save if it were event-driven. A
/// checksum comparison self-heals instead: the save updates the baseline and the asset together,
/// so they agree the moment it completes.
pub fn sync_workspace_dirty(
    mut dirty: ResMut<WorkspaceDirty>,
    handle: Res<WorkspaceHandle>,
    baseline: Res<WorkspaceSaveBaseline>,
    files: Res<Assets<SndContents>>,
) {
    if !files.is_changed() && !baseline.is_changed() {
        return;
    }
    let Some(contents) = files.get(&handle.0) else {
        return;
    };
    dirty.0 = SndStoreChecksums::of(contents) != baseline.0;
}
