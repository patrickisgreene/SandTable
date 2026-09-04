use bevy::{ecs::observer::Observer, prelude::*};
use snd_app::AppState;

use super::{
    ActiveProfileTab, SelectedProfile,
    dropdowns::seed_theme_dropdown_items,
    keybindings::{RecordingBinding, capture_recording_binding},
    settings::{on_sensitivity_committed, seed_numeric_slot_text},
    sync::{
        capture_system_theme, sync_activate_button, sync_active_profile, sync_keybinding_rows,
        sync_new_profile_entities, sync_profile_dropdown_items, sync_profile_panel_visibility,
        sync_profile_revision_rows, sync_profile_tab, sync_settings_rows,
    },
};

pub struct ProfilePanelPlugin;

impl Plugin for ProfilePanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveProfileTab>()
            .init_resource::<SelectedProfile>()
            .init_resource::<RecordingBinding>();

        // `.chain()`'d so a profile switch / tab switch this frame is visible to the rows-rebuild
        // systems the same frame -- same reasoning as `VariablesPlugin`'s own chaining.
        // `sync_new_profile_entities` runs first so a profile created this frame ("New Profile")
        // is visible to every system after it -- same reasoning as `ThemePanelPlugin`'s own
        // `sync_new_theme_entities` ordering. `capture_recording_binding` runs before
        // `sync_keybinding_rows` so a completed capture (which clears `RecordingBinding`) is
        // reflected in the rebuilt rows the same frame.
        app.add_systems(
            Update,
            (
                sync_new_profile_entities,
                capture_system_theme,
                sync_active_profile,
                sync_profile_panel_visibility,
                sync_profile_tab,
                sync_profile_dropdown_items,
                sync_activate_button,
                sync_settings_rows,
                seed_numeric_slot_text,
                seed_theme_dropdown_items,
                sync_profile_revision_rows,
                capture_recording_binding,
                sync_keybinding_rows,
            )
                .chain()
                .run_if(in_state(AppState::Running)),
        );

        // `on_sensitivity_committed` listens for `ValueChange<f32>` bubbling up from `type_input`'s
        // internal `FeathersNumberInput`, which has no per-instance call site to attach `on(...)`
        // to -- same reasoning as `widgets::variables::observers::on_f32_value_changed`. The two
        // dropdowns' item-selected observers and the two tab buttons' observers all have their own
        // call site (this module builds those items/buttons itself), so they're attached inline
        // with `on(...)` instead and don't need registering here.
        app.world_mut()
            .spawn(Observer::new(on_sensitivity_committed).run_if(in_state(AppState::Running)));
    }
}
