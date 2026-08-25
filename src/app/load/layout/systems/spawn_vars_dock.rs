use bevy::prelude::*;

use crate::app::load::layout::LayoutTask;

pub fn spawn_vars_dock(mut done: Local<bool>, mut tasks: ResMut<LayoutTask>) {
    if *done {
        return;
    }
    tasks.remove(LayoutTask::VARS_DOCK);
    *done = true;
}
