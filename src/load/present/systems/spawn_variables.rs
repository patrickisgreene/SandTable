use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_variables(mut tasks: ResMut<PresentTask>) {
    tasks.remove(PresentTask::VARIABLES_WIDGET);
}
