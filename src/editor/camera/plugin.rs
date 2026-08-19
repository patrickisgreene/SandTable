use bevy::prelude::*;

use super::systems;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (systems::pan_camera, systems::zoom_camera));
    }
}
