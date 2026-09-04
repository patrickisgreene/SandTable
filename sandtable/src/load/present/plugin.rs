use bevy::prelude::*;
use snd_app::AppState;

use super::systems;
use crate::load::LoadState;

pub struct LoadPresentPlugin;

impl Plugin for LoadPresentPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Present), systems::begin_present);
        app.add_systems(
            Update,
            (
                (
                    systems::spawn_camera,
                    systems::spawn_grid,
                    systems::spawn_links_background,
                    systems::spawn_active_graph,
                    systems::spawn_file_widget,
                    systems::spawn_main_menu,
                    systems::spawn_variables,
                    systems::spawn_registered_panels,
                ),
                systems::finish_present,
            )
                .chain()
                .run_if(in_state(LoadState::Present)),
        );
        app.add_systems(
            Update,
            (systems::switch_panel_tabs, systems::clamp_floating_panels)
                .run_if(in_state(AppState::Running)),
        );
    }
}
