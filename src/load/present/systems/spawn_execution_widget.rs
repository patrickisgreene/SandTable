use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_execution_widget(mut tasks: ResMut<PresentTask>) {
    tasks.remove(PresentTask::EXECUTION_WIDGET);
}
