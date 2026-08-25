use bevy::prelude::*;

use crate::{app::load::present::PresentTask, edit::commands::LoadViewedGraph};

pub fn spawn_active_graph(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PresentTask>,
) {
    if *done {
        return;
    }
    commands.queue(LoadViewedGraph);
    tasks.remove(PresentTask::ACTIVE_GRAPH);
    *done = true;
}
