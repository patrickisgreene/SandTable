use bevy::prelude::*;
use snd_app::{
    CliArgs, DialogKind, RunningState,
    core::{
        PendingConflictSession, PendingLinkedFilesOps, PendingPropertiesOps, PendingSaveConflicts,
        PendingVariablesOps, SessionClientId, WorkingGraphRevisions, WorkspaceHandle,
        WorkspacePath, WorkspaceSaveBaseline,
    },
};
use snd_file::{SndContents, SndFileWriter, SndSaveResult, SndStoreChecksums};

use crate::{
    elements::save_as_panel::save_as_panel,
    widgets::{DialogActionKind, PendingAction},
};

/// Opens the Save-As panel unconditionally -- used both by `attempt_save`'s no-path fallback and
/// by an explicit "Save As" menu action, which should prompt regardless of whether a
/// [`WorkspacePath`] already exists. A no-op outside `RunningState::Edit`: reached both from a
/// keybinding/menu button (not otherwise gated) and from `attempt_save` below, and there's nothing
/// to save while the graph is locked (a dialog is already open, or the graph is executing/tracing).
pub fn open_save_as_panel(world: &mut World) {
    if !world.resource::<State<RunningState>>().get().is_edit() {
        return;
    }
    open_save_as_panel_with(world, DialogActionKind::Proceed(None));
}

/// The guard-free half of [`open_save_as_panel`], for callers that are already managing their own
/// `RunningState::Dialog` transition and know it's safe to open this -- e.g.
/// `SaveThenProceed`/`UnsavedChanges`'s Save button falling back to Save As when there's no
/// [`WorkspacePath`] yet, which needs to carry `action`'s pending continuation forward rather than
/// dropping it (what the plain, no-continuation [`open_save_as_panel`] always passes).
pub(crate) fn open_save_as_panel_with(world: &mut World, action: DialogActionKind) {
    world
        .resource_mut::<NextState<RunningState>>()
        .set(RunningState::Dialog(DialogKind::SaveAs));
    let workspace_dir = world.resource::<CliArgs>().workspace_dir();
    if let Err(err) = world.spawn_scene(save_as_panel(workspace_dir, action)) {
        error!("open_save_as_panel: failed to open the Save As panel: {err:?}");
    }
}

/// Attempts to save the current workspace asset to disk. A no-op outside `RunningState::Edit` --
/// see [`open_save_as_panel`]'s own doc comment for why. See [`attempt_save_unchecked`] for the
/// actual save logic.
pub fn attempt_save(world: &mut World) {
    if !world.resource::<State<RunningState>>().get().is_edit() {
        return;
    }
    attempt_save_unchecked(world);
}

/// The guard-free half of [`attempt_save`], for dialog-continuation flows (`SaveThenProceed`,
/// Save-As's own confirm handler) that are already managing their own `RunningState::Dialog`
/// transition and know it's safe to save right now -- with the checked guard in place, those
/// flows' Save action would always silently no-op, since by the time they run the state is
/// already `Dialog`, never `Edit`.
///
/// Replays local changes since [`WorkspaceSaveBaseline`] onto whatever's actually on disk (see
/// [`SndFileWriter::save`]).
///
/// If there's no [`WorkspacePath`] yet (a brand-new, never-saved workspace), opens the Save-As
/// panel instead -- there's nowhere to write to until the user names one.
///
/// If a [`PendingSaveConflicts`] session already exists (this is a retry after the user picked
/// sides in the conflicts panel), its accumulated resolutions are reused; a `Saved` result clears
/// the session, a fresh `Conflicts` result replaces it (keeping the same resolutions -- see
/// `snd_file::SndFileWriter::save`'s own doc comment for why a resolved id can still reappear:
/// force-applying the local side isn't infallible, e.g. `InvalidNodeId` if the node was *also*
/// deleted by whoever we're overriding).
///
/// Returns whether the save actually landed clean (`Saved`) -- `false` on a conflict, an I/O
/// error, or the no-path fallback -- so a caller chaining a pending action afterward (like
/// opening a different workspace) can tell whether it's safe to proceed. Deliberately computed
/// from the save's own result rather than re-reading `WorkspaceDirty`: that resource is only kept
/// current by a system gated `run_if(in_state(RunningState::Edit))`, so it wouldn't reflect this
/// save at all while still inside a `Dialog` state.
pub(crate) fn attempt_save_unchecked(world: &mut World) -> bool {
    let Some(path) = world
        .get_resource::<WorkspacePath>()
        .map(|path| path.0.clone())
    else {
        open_save_as_panel(world);
        return false;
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
        return false;
    };
    let baseline = world.resource::<WorkspaceSaveBaseline>().0;
    let pending_properties_ops = world.resource::<PendingPropertiesOps>().0.clone();
    let pending_linked_files_ops = world.resource::<PendingLinkedFilesOps>().0.clone();
    let pending_variables_ops = world.resource::<PendingVariablesOps>().0.clone();
    let author = world.resource::<SessionClientId>().0;

    let result = SndFileWriter::new(&path).save(
        contents,
        &baseline,
        pending_properties_ops,
        pending_linked_files_ops,
        pending_variables_ops,
        author,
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
            world.resource_mut::<PendingVariablesOps>().0 = Default::default();
            world.resource_mut::<PendingSaveConflicts>().0 = None;
            world.resource_mut::<WorkingGraphRevisions>().0.clear();
            true
        },
        Ok(SndSaveResult::Conflicts(conflicts)) => {
            world.resource_mut::<PendingSaveConflicts>().0 = Some(PendingConflictSession {
                conflicts,
                resolutions,
            });
            false
        },
        Err(err) => {
            error!("Failed to save workspace to {path:?}: {err:?}");
            false
        },
    }
}

/// Shared tail for `SaveThenProceed` and Save-As's own confirm handler when it's chaining a
/// pending action: carries out `pending` if `saved_clean`, always returning to
/// `RunningState::Edit` regardless. If the save didn't land clean, `pending` is simply dropped --
/// the always-on `conflict_panel`/an error log already surfaced why, and the user can just retry
/// whatever they were doing once that's resolved.
pub(crate) fn proceed_after_save(world: &mut World, pending: PendingAction, saved_clean: bool) {
    world
        .resource_mut::<NextState<RunningState>>()
        .set(RunningState::Edit);
    if saved_clean {
        match pending {
            PendingAction::OpenWorkspace(path) => {
                crate::edit::commands::OpenWorkspace { path }.apply(world);
            },
        }
    }
}
