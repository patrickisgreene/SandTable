use bevy::prelude::*;

use crate::app::load::{LoadState, populate::systems};

pub struct LoadPopulatePlugin;

impl Plugin for LoadPopulatePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Populate), systems::begin_populate);
        app.add_systems(
            Update,
            (
                (
                    systems::spawn_graphs,
                    systems::spawn_themes,
                    systems::spawn_profiles,
                    systems::spawn_executions,
                    systems::spawn_reference_files,
                ),
                systems::finish_populate,
            )
                .chain()
                .run_if(in_state(LoadState::Populate)),
        );
    }
}
