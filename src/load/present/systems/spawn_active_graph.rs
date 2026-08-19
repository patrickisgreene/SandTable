use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_active_graph(mut done: Local<bool>, mut tasks: ResMut<PresentTask>) {
    if *done {
        return;
    }
    tasks.remove(PresentTask::ACTIVE_GRAPH);
    *done = true;
}
