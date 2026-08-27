use bevy::{feathers::controls::ButtonVariant, prelude::*};

use super::{
    ActivePanel, AppearanceButton, DropdownBackdrop, PanelKind, ProfilesButton, RevisionsButton,
    VariablesButton,
};

type ButtonsQuery<'a> = (
    Has<RevisionsButton>,
    Has<AppearanceButton>,
    Has<ProfilesButton>,
    Has<VariablesButton>,
    &'a mut ButtonVariant,
);

/// Shows/hides the darkening backdrop, and highlights whichever button opened it (`Primary`),
/// dimming the rest (`Plain`), whenever [`ActivePanel`] changes. Variables, Revisions, Profiles,
/// and Appearance each have their own real content (`crate::widgets::variables::variables_panel`,
/// `crate::widgets::revisions::revisions_panel`, `crate::widgets::profile_panel::profile_panel`,
/// `crate::widgets::theme_panel::theme_panel`, shown by their own visibility-sync systems) -- but
/// the backdrop keys off *any* of the four being active, since it's shared chrome.
pub(super) fn sync_active_panel(
    active: Res<ActivePanel>,
    mut backdrop: Query<&mut Node, With<DropdownBackdrop>>,
    mut buttons: Query<ButtonsQuery>,
) {
    if !active.is_changed() {
        return;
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
