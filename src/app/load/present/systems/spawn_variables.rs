use bevy::prelude::*;

use crate::app::load::present::PresentTask;

pub fn spawn_variables(mut done: Local<bool>, mut tasks: ResMut<PresentTask>) {
    if *done {
        return;
    }
    tasks.remove(PresentTask::VARIABLES_WIDGET);
    *done = true;
}
