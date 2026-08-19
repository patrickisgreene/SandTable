use bevy::prelude::*;

use crate::core::{INTERFACE_LAYER, InterfaceCamera};

pub fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        InterfaceCamera,
        Camera {
            order: 1,
            ..default()
        },
        INTERFACE_LAYER,
    ));
}
