//! Free functions that open the `RunningState::Dialog`-driven modals introduced alongside the
//! file picker: the picker itself (a no-op outside `RunningState::Edit`, same guard
//! `persistence::open_save_as_panel` uses, since every entry point -- menus, keybindings, a
//! `PathWidget`'s edit button -- starts from `Edit`) and the unsaved-changes confirmation (always
//! guard-free: its only caller, the file picker's own confirm handler, is already inside
//! `RunningState::Dialog(DialogKind::PickFile)` when it decides a pick needs this confirmation,
//! so a checked entry point here would always no-op).

use std::path::PathBuf;

use bevy::{ecs::system::SystemState, prelude::*};
use snd_app::{DialogKind, RunningState, VerificationFailure};
use snd_graph::{NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath};

use crate::{
    elements::{
        file_picker::file_picker, unsaved_changes_dialog::unsaved_changes_dialog,
        verification_failed_dialog::verification_failed_dialog,
    },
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

/// The trigger-time pre-flight fallback (`design/system/SystemExecution.md`'s "Live validation"
/// section) -- reached from `editor::commands::RunTarget` when verification found problems, or
/// from the Run button's own "why is this disabled" click while `snd_exec::GraphValidation` has
/// already gated it off. Always guard-free, same reasoning as [`open_unsaved_changes_dialog`]:
/// every caller already knows it's appropriate to show this.
pub(crate) fn open_verification_failed_dialog(
    world: &mut World,
    failures: Vec<VerificationFailure>,
) {
    let messages = describe_verification_failures(world, &failures);
    world
        .resource_mut::<NextState<RunningState>>()
        .set(RunningState::Dialog(DialogKind::VerificationFailed(
            failures,
        )));
    if let Err(err) = world.spawn_scene(verification_failed_dialog(messages)) {
        error!(
            "open_verification_failed_dialog: failed to open the verification-failed dialog: {err:?}"
        );
    }
}

/// One line per failure: the node's own label (via [`NodeRegistry`], looked up through whichever
/// currently-spawned card carries a matching [`NodeGraphId`] -- may not resolve for a node inside
/// a `Subgraph` that isn't the currently-viewed graph) plus [`VerificationFailure::describe`]'s
/// detail.
fn describe_verification_failures(
    world: &mut World,
    failures: &[VerificationFailure],
) -> Vec<String> {
    let mut state = SystemState::<(
        NodeRegistry,
        Query<(&NodeGraphId, &NodeTypePath, &NodeProperties)>,
    )>::new(world);
    let (registry, cards) = state.get(world).unwrap();

    failures
        .iter()
        .map(|failure| {
            let label = cards
                .iter()
                .find(|(id, ..)| id.0 == failure.node)
                .and_then(|(_, type_path, properties)| {
                    registry
                        .get_descriptor(&type_path.0, &properties.0)
                        .map(|descriptor| descriptor.label().to_string())
                })
                .unwrap_or_else(|| failure.node.to_string());
            format!("{label}: {}", failure.describe())
        })
        .collect()
}
