use bevy::prelude::*;

use crate::app::load::layout::LayoutTask;

pub fn spawn_exec_dock(mut done: Local<bool>, mut tasks: ResMut<LayoutTask>) {
    if *done {
        return;
    }
    tasks.remove(LayoutTask::EXEC_DOCK);
    *done = true;
}
