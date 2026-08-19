use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_camera(mut commands: Commands, mut tasks: ResMut<PresentTask>) {
    commands.spawn((
        Camera2d,
        Camera {
            order: 0,
            ..default()
        },
    ));
    tasks.remove(PresentTask::CAMERA);
}
