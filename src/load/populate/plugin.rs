use bevy::prelude::*;

use crate::load::{LoadState, populate::systems};

pub struct LoadPopulatePlugin;

impl Plugin for LoadPopulatePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Populate), systems::begin_populate);
        app.add_systems(OnExit(LoadState::Populate), systems::finish_populate);
        app.add_systems(
            OnEnter(LoadState::Populate),
            (
                systems::spawn_graphs,
                systems::spawn_themes,
                systems::spawn_profiles,
                systems::spawn_executions,
                systems::spawn_reference_files,
            )
                .after(systems::begin_populate),
        );
    }
}
