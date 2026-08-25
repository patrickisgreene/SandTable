use bevy::prelude::*;

use crate::app::load::layout::LayoutTask;

pub fn spawn_file_dock(mut done: Local<bool>, mut tasks: ResMut<LayoutTask>) {
    if *done {
        return;
    }
    tasks.remove(LayoutTask::FILE_DOCK);
    *done = true;
}
