//! What a modal dialog spawned into `RunningState::Dialog` should do once the user resolves it.
//! Generalizes `save_as_panel`'s original single-purpose `SaveAsTargetDir` so `file_picker`,
//! `save_as_panel`, and `unsaved_changes_dialog` can all share one continuation mechanism.

use std::path::PathBuf;

use bevy::prelude::*;

/// What a resolved dialog should do -- carried by [`DialogAction`], the component that actually
/// lives on the dialog's own entity.
#[derive(Clone, Default)]
pub enum DialogActionKind {
    /// A `PickFile` modal's chosen file replaces the whole loaded workspace.
    #[default]
    OpenWorkspace,
    /// A `PickFile` modal's chosen file is written into this entity's `EditableText` (a path
    /// widget's own text input).
    SetPathTarget(Entity),
    /// An `UnsavedChanges`/`SaveAs` modal's Save/Discard button should, once the save actually
    /// lands (or is skipped via Discard), carry out this. `None` when Save As was opened directly
    /// (menu/keybinding) with nothing queued behind it.
    Proceed(Option<PendingAction>),
}

/// Lives on the same entity as `DarkenedBackdrop` (the dialog's own root); confirm/cancel/save/
/// discard handlers walk `ChildOf` ancestors to reach it, exactly as `save_as_panel::confirm_save_as`
/// already does for `SaveAsTargetDir`. A thin wrapper rather than deriving `Component` on
/// [`DialogActionKind`] itself: bsn!'s component-attachment syntax wants a `TypeName({expr})`
/// tuple-struct constructor for an already-built value (the same pattern
/// `elements::conflict_panel::ConflictRowTarget` uses), not a bare enum value.
#[derive(Component, Default, Clone)]
pub struct DialogAction(pub DialogActionKind);

/// An action deferred behind a save/discard/cancel decision. Designed to grow (`Quit`,
/// `NewWorkspace`, ...) without touching `DialogActionKind` itself.
#[derive(Clone)]
pub enum PendingAction {
    OpenWorkspace(PathBuf),
}
