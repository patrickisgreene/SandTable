use bevy::prelude::*;
use snd_app::AppState;

use super::systems;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (systems::pan_camera, systems::zoom_camera).run_if(in_state(AppState::Running)),
        );
    }
}
