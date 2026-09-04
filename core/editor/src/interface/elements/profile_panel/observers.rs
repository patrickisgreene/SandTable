use bevy::{prelude::*, ui_widgets::Activate};
use smol_str::SmolStr;
use snd_app::core::WorkspaceActiveProfile;
use snd_file::{
    RawValue,
    properties::{PropertiesEdit, PropertiesEditOperations},
};

use super::{ActiveProfileTab, ProfileTab, SelectedProfile};
use crate::edit::persistence::PropertiesWriter;

pub(super) fn select_settings_tab(_activate: On<Activate>, mut tab: ResMut<ActiveProfileTab>) {
    tab.0 = ProfileTab::Settings;
}

pub(super) fn select_revisions_tab(_activate: On<Activate>, mut tab: ResMut<ActiveProfileTab>) {
    tab.0 = ProfileTab::Revisions;
}

/// Makes the profile currently being browsed the live profile and persists that choice in the
/// file-wide properties domain. Runtime consumers react to `WorkspaceActiveProfile` immediately;
/// the properties operation ensures the same profile is restored on the next load.
pub(super) fn activate_selected_profile(
    _activate: On<Activate>,
    selected: Res<SelectedProfile>,
    mut active: ResMut<WorkspaceActiveProfile>,
    mut writer: PropertiesWriter,
) {
    let Some(profile_id) = selected.0 else {
        return;
    };
    if active.0 == Some(profile_id) {
        return;
    }

    let mut ops = PropertiesEditOperations::new();
    ops.push(PropertiesEdit::Insert(
        SmolStr::new_static("active_profile"),
        RawValue::from_uuid(profile_id),
    ));
    if writer.apply(ops) {
        active.0 = Some(profile_id);
    }
}
