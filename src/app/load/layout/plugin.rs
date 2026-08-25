use bevy::prelude::*;

use super::systems;
use crate::app::load::LoadState;

pub struct LoadLayoutPlugin;

impl Plugin for LoadLayoutPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Layout), systems::begin_layout);
        app.add_systems(
            Update,
            (
                (
                    systems::spawn_exec_dock,
                    systems::spawn_file_dock,
                    systems::spawn_menu_dock,
                    systems::spawn_vars_dock,
                ),
                systems::finish_layout,
            )
                .chain()
                .run_if(in_state(LoadState::Layout)),
        );
    }
}
