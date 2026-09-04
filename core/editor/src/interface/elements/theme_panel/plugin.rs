use bevy::prelude::*;
use snd_app::AppState;

use super::{
    SelectedTheme,
    sync::{
        sync_color_rows, sync_live_theme_preview, sync_new_theme_entities, sync_save_as_button,
        sync_save_switch, sync_theme_dropdown_items, sync_theme_panel_visibility,
        sync_theme_revision_rows,
    },
};

pub struct ThemePanelPlugin;

impl Plugin for ThemePanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedTheme>();

        // `.chain()`'d so a theme switch this frame is visible to the row-rebuild/live-preview
        // systems the same frame -- same reasoning as `ProfilePanelPlugin`'s own chaining.
        // `sync_new_theme_entities` runs first so a theme created this frame (e.g. "Save As") is
        // visible to every system after it; `sync_live_theme_preview` isn't gated on the panel
        // being open (see its own docs), but stays in the chain for ordering simplicity -- it's a
        // no-op read when nothing changed.
        app.add_systems(
            Update,
            (
                sync_new_theme_entities,
                sync_theme_panel_visibility,
                sync_theme_dropdown_items,
                sync_color_rows,
                sync_theme_revision_rows,
                sync_save_switch,
                sync_save_as_button,
                sync_live_theme_preview,
            )
                .chain()
                .run_if(in_state(AppState::Running)),
        );
    }
}
