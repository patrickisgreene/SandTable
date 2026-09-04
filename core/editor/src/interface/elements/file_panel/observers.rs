use bevy::{prelude::*, ui_widgets::Activate};

use super::{ActivePanel, PanelKind};

pub(super) fn toggle_revisions(_activate: On<Activate>, mut active: ResMut<ActivePanel>) {
    toggle(&mut active, PanelKind::Revisions);
}

pub(super) fn toggle_appearance(_activate: On<Activate>, mut active: ResMut<ActivePanel>) {
    toggle(&mut active, PanelKind::Appearance);
}

pub(super) fn toggle_profiles(_activate: On<Activate>, mut active: ResMut<ActivePanel>) {
    toggle(&mut active, PanelKind::Profiles);
}

pub(super) fn toggle_variables(_activate: On<Activate>, mut active: ResMut<ActivePanel>) {
    toggle(&mut active, PanelKind::Variables);
}

/// Clicking the darkening backdrop (i.e. anywhere outside the header pill/dropdown content)
/// closes whichever panel is open.
pub(super) fn close_on_backdrop_click(_click: On<Pointer<Click>>, mut active: ResMut<ActivePanel>) {
    active.0 = None;
}

/// Clicking the button that owns the currently-open panel closes it again; clicking a different
/// button switches straight to that one.
fn toggle(active: &mut ActivePanel, kind: PanelKind) {
    active.0 = if active.0 == Some(kind) {
        None
    } else {
        Some(kind)
    };
}
