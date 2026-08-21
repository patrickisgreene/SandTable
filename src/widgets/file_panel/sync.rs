use bevy::{feathers::controls::ButtonVariant, prelude::*};

use super::{
    ActivePanel, AppearanceButton, DropdownBackdrop, DropdownPanel, PanelKind, ProfilesButton,
    RevisionsButton, VariablesButton,
};

/// Shows/hides the generic dropdown panel and the darkening backdrop, and highlights whichever
/// button opened it (`Primary`), dimming the rest (`Plain`), whenever [`ActivePanel`] changes.
/// The generic panel only ever shows for Revisions/Appearance/Profiles now -- Variables has its
/// own real content (`crate::widgets::variables::variables_panel`, shown by
/// `widgets::variables::sync::sync_variables_panel_visibility`) -- but the backdrop still keys
/// off *any* of the four being active, since it's shared chrome.
pub(super) fn sync_active_panel(
    active: Res<ActivePanel>,
    mut panel: Query<&mut Node, (With<DropdownPanel>, Without<DropdownBackdrop>)>,
    mut backdrop: Query<&mut Node, (With<DropdownBackdrop>, Without<DropdownPanel>)>,
    mut buttons: Query<(
        Has<RevisionsButton>,
        Has<AppearanceButton>,
        Has<ProfilesButton>,
        Has<VariablesButton>,
        &mut ButtonVariant,
    )>,
) {
    if !active.is_changed() {
        return;
    }

    if let Ok(mut node) = panel.single_mut() {
        node.display = if matches!(
            active.0,
            Some(PanelKind::Revisions | PanelKind::Appearance | PanelKind::Profiles)
        ) {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut node) = backdrop.single_mut() {
        node.display = if active.0.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }

    for (is_revisions, is_appearance, is_profiles, is_variables, mut variant) in &mut buttons {
        let kind = if is_revisions {
            PanelKind::Revisions
        } else if is_appearance {
            PanelKind::Appearance
        } else if is_profiles {
            PanelKind::Profiles
        } else if is_variables {
            PanelKind::Variables
        } else {
            continue;
        };
        *variant = if active.0 == Some(kind) {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Plain
        };
    }
}
