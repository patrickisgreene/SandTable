//! Backdrop interaction plugin.
use bevy::{feathers::controls::FeathersMenuPopup, prelude::*};

use super::BACKDROP_Z_INDEX;

/// Keeps feather's floating overlays (`FeathersMenuPopup`, i.e. what [`enum_select`] and friends
/// drop down) rendering above the app's own top chrome. Feathers pins those popups at
/// `GlobalZIndex(100)` -- chosen to clear ordinary content like resting node cards, but miles
/// below [`BACKDROP_Z_INDEX`], which everything modal-ish here uses (see [`super`] for the tier
/// rules). A dropdown opened from inside such chrome (e.g. a variable row's type-select inside
/// the variables panel) would otherwise spawn underneath the very panel it belongs to,
/// unclickable.
///
/// Popups are transient by nature, so the standard layering rule applies: they always float
/// above *everything*, including the chrome that spawned them.
///
/// [`enum_select`]: crate::widgets::enum_select::enum_select
pub struct BackdropPlugin;

impl Plugin for BackdropPlugin {
    fn build(&self, app: &mut App) {
        // Polling rather than an `Add` observer so the override is guaranteed to land *after*
        // the popup scene's own bundled `GlobalZIndex(100)` -- by the time this sees a popup, its
        // whole scene has been applied. One-shot per popup entity, no per-frame cost otherwise.
        app.add_systems(Update, elevate_feathers_menu_popups);
    }
}

fn elevate_feathers_menu_popups(
    popups: Query<Entity, Added<FeathersMenuPopup>>,
    mut commands: Commands,
) {
    for popup in &popups {
        commands
            .entity(popup)
            .insert(GlobalZIndex(BACKDROP_Z_INDEX + 1));
    }
}
