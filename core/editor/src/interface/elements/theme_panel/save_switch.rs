//! The "save changes to file" switch: per-profile, not file-wide -- see THEMES.md's "Save-to-file
//! switch scope" decision. Stored as the active profile's `"theme_edits_persist"` bool attribute.
//! Off by default (no attribute stored yet): a picker edit only touches the in-memory preview.
//! Wiring the actual edit-commit path through [`ThemeWriter`](crate::editor::persistence::ThemeWriter)
//! is a follow-up step -- this one just gets the switch itself reflecting/writing the flag.

use bevy::{
    feathers::{controls::FeathersToggleSwitch, display::label_dim},
    prelude::*,
    ui_widgets::ValueChange,
};
use smol_str::SmolStr;
use snd_app::core::{WorkspaceActiveProfile, WorkspaceHandle};
use snd_file::{
    RawValue, RecordId, SndContents,
    listmap::{ListMapEdit, ListMapEditOperations},
};

use crate::edit::persistence::ProfileWriter;

pub(super) const THEME_EDITS_PERSIST_KEY: &str = "theme_edits_persist";

/// Whether `profile_id`'s `"theme_edits_persist"` attribute is set to `true` -- `false` if it has
/// no value stored yet, or the workspace asset isn't loaded. Shared by [`sync::sync_save_switch`]
/// (seeding the switch's visual state) and `color_picker`'s edit-commit path (deciding whether a
/// finished drag should write through `ThemeWriter`).
///
/// [`sync::sync_save_switch`]: super::sync::sync_save_switch
pub(super) fn profile_theme_edits_persist(
    profile_id: RecordId,
    handle: &WorkspaceHandle,
    files: &Assets<SndContents>,
) -> bool {
    files
        .get(&handle.0)
        .and_then(|file| file.profiles.current_revision_state(profile_id).ok())
        .and_then(|state| {
            state
                .attributes
                .get(THEME_EDITS_PERSIST_KEY)
                .and_then(RawValue::as_bool)
        })
        .is_some_and(|value| value)
}

/// Marks the switch entity itself (`@FeathersToggleSwitch`'s scene root, not a descendant) so
/// [`super::sync::sync_save_switch`] can find it to seed/update its `Checked` state.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ThemeSaveSwitch;

/// A label plus the switch. Starts unchecked -- [`super::sync::sync_save_switch`] seeds its real
/// state from the active profile's attribute the moment it's spawned (same "can't take an initial
/// value at spawn time" reasoning `profile_panel::settings::seed_numeric_slot_text` documents).
pub(super) fn theme_save_switch_row() -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            label_dim("Save changes to file"),
            (@FeathersToggleSwitch ThemeSaveSwitch on(on_save_switch_changed)),
        ]
    }
}

/// Commits the new switch state straight onto the active profile's `"theme_edits_persist"`
/// attribute. Does nothing if there's no active profile -- there's nothing to attach the flag to.
fn on_save_switch_changed(
    change: On<ValueChange<bool>>,
    active_profile: Res<WorkspaceActiveProfile>,
    mut writer: ProfileWriter,
) {
    let Some(profile_id) = active_profile.0 else {
        return;
    };
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new_static(THEME_EDITS_PERSIST_KEY),
        RawValue::from_bool(change.value),
    ));
    writer.revise(profile_id, ops);
}
