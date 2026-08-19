use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_execution_widget(mut done: Local<bool>, mut tasks: ResMut<PresentTask>) {
    if *done {
        return;
    }
    tasks.remove(PresentTask::EXECUTION_WIDGET);
    *done = true;
}
