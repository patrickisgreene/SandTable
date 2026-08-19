use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_active_graph(mut tasks: ResMut<PresentTask>) {
    tasks.remove(PresentTask::ACTIVE_GRAPH);
}
