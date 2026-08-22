use bevy::prelude::*;

use crate::{editor::commands::LoadViewedGraph, load::present::PresentTask};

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
