use bevy::prelude::*;
use snd_app::core::{EDITOR_LAYER, EditorCamera};

use crate::load::present::PresentTask;

pub fn spawn_camera(mut done: Local<bool>, mut commands: Commands, mut tasks: ResMut<PresentTask>) {
    if *done {
        return;
    }
    commands.spawn((
        Camera2d,
        EditorCamera,
        Camera {
            order: 0,
            ..default()
        },
        EDITOR_LAYER,
    ));
    tasks.remove(PresentTask::CAMERA);
    *done = true;
}
