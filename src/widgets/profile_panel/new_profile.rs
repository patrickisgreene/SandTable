//! "New Profile" button: the only way to create a profile record at all -- unlike themes, there's
//! no builtin profile to fork from, so this just creates a blank one and selects it.

use bevy::{
    feathers::{
        controls::FeathersButton,
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
use smol_str::SmolStr;
use sndfile::{
    RecordId, SndData,
    listmap::{ListMapEdit, ListMapEditOperations},
};

use super::SelectedProfile;
use crate::editor::persistence::ProfileWriter;

pub(super) fn new_profile_button() -> impl Scene {
    bsn! {
        @FeathersButton {
            @caption: bsn! { Text("New Profile") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        on(on_new_profile_clicked)
    }
}

/// Mints a brand new profile record (`ProfileWriter::revise`'s own "create on first use" handles
/// the rest -- same as [`super::settings::on_sensitivity_committed`] writing into a profile that
/// doesn't have a `ListMapState` entry yet), labels it "New Profile", and selects it in this
/// panel. [`super::sync::sync_new_profile_entities`] spawns the corresponding `WorkspaceProfile`
/// entity once the write lands -- this doesn't do it directly, since a `WorkspaceProfile` for an
/// id nothing else agrees exists yet would be one more thing to keep in sync by hand.
fn on_new_profile_clicked(
    _activate: On<Activate>,
    mut selected: ResMut<SelectedProfile>,
    mut writer: ProfileWriter,
) {
    let new_id = RecordId::new_v4();
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new_static("label"),
        SndData::String("New Profile".to_string()),
    ));
    writer.revise(new_id, ops);

    selected.0 = Some(new_id);
}
