//! Free functions that open the `RunningState::Dialog`-driven modals introduced alongside the
//! file picker: the picker itself (a no-op outside `RunningState::Edit`, same guard
//! `persistence::open_save_as_panel` uses, since every entry point -- menus, keybindings, a
//! `PathWidget`'s edit button -- starts from `Edit`) and the unsaved-changes confirmation (always
//! guard-free: its only caller, the file picker's own confirm handler, is already inside
//! `RunningState::Dialog(DialogKind::PickFile)` when it decides a pick needs this confirmation,
//! so a checked entry point here would always no-op).

use std::path::PathBuf;

use bevy::prelude::*;
use snd_app::{DialogKind, RunningState};

use crate::{
    elements::{file_picker::file_picker, unsaved_changes_dialog::unsaved_changes_dialog},
    widgets::{DialogActionKind, PendingAction},
};

/// A no-op outside `RunningState::Edit` -- see this module's own doc comment for why.
pub(crate) fn open_file_picker(
    world: &mut World,
    dir: PathBuf,
    action: DialogActionKind,
    confirm_label: &'static str,
    extensions: Option<&'static [&'static str]>,
) {
    if !world.resource::<State<RunningState>>().get().is_edit() {
        return;
    }
    world
        .resource_mut::<NextState<RunningState>>()
        .set(RunningState::Dialog(DialogKind::PickFile));
    if let Err(err) = world.spawn_scene(file_picker(dir, action, confirm_label, extensions)) {
        error!("open_file_picker: failed to open the file picker: {err:?}");
    }
}

/// Always guard-free -- see this module's own doc comment for why.
pub(crate) fn open_unsaved_changes_dialog(world: &mut World, pending: PendingAction) {
    world
        .resource_mut::<NextState<RunningState>>()
        .set(RunningState::Dialog(DialogKind::UnsavedChanges));
    if let Err(err) = world.spawn_scene(unsaved_changes_dialog(pending)) {
        error!("open_unsaved_changes_dialog: failed to open the unsaved-changes dialog: {err:?}");
    }
}
