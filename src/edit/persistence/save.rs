use bevy::prelude::*;
use snd_file::{SndContents, SndFileWriter, SndSaveResult, SndStoreChecksums};

use crate::{
    app::{
        CliArgs, RunningState,
        core::{
            PendingConflictSession, PendingLinkedFilesOps, PendingPropertiesOps,
            PendingSaveConflicts, WorkingGraphRevisions, WorkspaceHandle, WorkspacePath,
            WorkspaceSaveBaseline,
        },
    },
    elements::save_as_panel::save_as_panel,
};

/// Opens the Save-As panel unconditionally -- used both by `attempt_save`'s no-path fallback and
/// by an explicit "Save As" menu action, which should prompt regardless of whether a
/// [`WorkspacePath`] already exists. A no-op outside `RunningState::Edit`: reached both from a
/// keybinding/menu button (not otherwise gated) and from `attempt_save` below, and there's nothing
/// to save while the graph is locked.
pub fn open_save_as_panel(world: &mut World) {
    if !world.resource::<State<RunningState>>().get().is_edit() {
        return;
    }

    let workspace_dir = world.resource::<CliArgs>().workspace_dir();
    if let Err(err) = world.spawn_scene(save_as_panel(workspace_dir)) {
        error!("open_save_as_panel: failed to open the Save As panel: {err:?}");
    }
}

/// Attempts to save the current workspace asset to disk, replaying local changes since
/// [`WorkspaceSaveBaseline`] onto whatever's actually on disk (see [`SndFileWriter::save`]).
///
/// If there's no [`WorkspacePath`] yet (a brand-new, never-saved workspace), opens the Save-As
/// panel instead -- there's nowhere to write to until the user names one.
///
/// If a [`PendingSaveConflicts`] session already exists (this is a retry after the user picked
/// sides in the conflicts panel), its accumulated resolutions are reused; a `Saved` result clears
/// the session, a fresh `Conflicts` result replaces it (keeping the same resolutions -- see
/// `snd_file::SndFileWriter::save`'s own doc comment for why a resolved id can still reappear:
/// force-applying the local side isn't infallible, e.g. `InvalidNodeId` if the node was *also*
/// deleted by whoever we're overriding). A no-op outside `RunningState::Edit` -- see
/// `open_save_as_panel`'s own doc comment for why.
pub fn attempt_save(world: &mut World) {
    if !world.resource::<State<RunningState>>().get().is_edit() {
        return;
    }

    let Some(path) = world
        .get_resource::<WorkspacePath>()
        .map(|path| path.0.clone())
    else {
        open_save_as_panel(world);
        return;
    };

    let resolutions = world
        .resource_mut::<PendingSaveConflicts>()
        .0
        .take()
        .map(|session| session.resolutions)
        .unwrap_or_default();

    let handle = world.resource::<WorkspaceHandle>().0.clone();
    let Some(contents) = world.resource::<Assets<SndContents>>().get(&handle) else {
        warn!("attempt_save: workspace asset not loaded");
        return;
    };
    let baseline = world.resource::<WorkspaceSaveBaseline>().0;
    let pending_properties_ops = world.resource::<PendingPropertiesOps>().0.clone();
    let pending_linked_files_ops = world.resource::<PendingLinkedFilesOps>().0.clone();

    let result = SndFileWriter::new(&path).save(
        contents,
        &baseline,
        pending_properties_ops,
        pending_linked_files_ops,
        &resolutions,
        true,
    );

    match result {
        Ok(SndSaveResult::Saved(merged)) => {
            let new_baseline = SndStoreChecksums::of(&merged);
            if let Some(mut current) = world.resource_mut::<Assets<SndContents>>().get_mut(&handle)
            {
                *current = merged;
            }
            world.resource_mut::<WorkspaceSaveBaseline>().0 = new_baseline;
            world.resource_mut::<PendingPropertiesOps>().0 = Default::default();
            world.resource_mut::<PendingLinkedFilesOps>().0 = Default::default();
            world.resource_mut::<PendingSaveConflicts>().0 = None;
            world.resource_mut::<WorkingGraphRevisions>().0.clear();
        },
        Ok(SndSaveResult::Conflicts(conflicts)) => {
            world.resource_mut::<PendingSaveConflicts>().0 = Some(PendingConflictSession {
                conflicts,
                resolutions,
            });
        },
        Err(err) => {
            error!("Failed to save workspace to {path:?}: {err:?}");
        },
    }
}
