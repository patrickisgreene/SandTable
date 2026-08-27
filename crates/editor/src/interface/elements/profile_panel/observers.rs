use bevy::{prelude::*, ui_widgets::Activate};

use super::{ActiveProfileTab, ProfileTab};

pub(super) fn select_settings_tab(_activate: On<Activate>, mut tab: ResMut<ActiveProfileTab>) {
    tab.0 = ProfileTab::Settings;
}

pub(super) fn select_revisions_tab(_activate: On<Activate>, mut tab: ResMut<ActiveProfileTab>) {
    tab.0 = ProfileTab::Revisions;
}
