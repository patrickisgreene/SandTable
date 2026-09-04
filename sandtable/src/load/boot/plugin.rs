use bevy::prelude::*;
use snd_app::AppState;

use super::systems;
use crate::load::LoadState;

pub struct BootPlugin;

impl Plugin for BootPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(super::spinner::GraphSpinnerPlugin)
            .add_systems(PreStartup, systems::spawn_spinner)
            .add_systems(
                PreStartup,
                systems::spawn_camera.before(systems::spawn_spinner),
            )
            .add_systems(
                Update,
                systems::check_pipeline.run_if(in_state(LoadState::Boot)),
            )
            .add_systems(OnExit(AppState::Loading), systems::remove_spinner);
    }
}
