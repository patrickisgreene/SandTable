use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_file_widget(mut done: Local<bool>, mut tasks: ResMut<PresentTask>) {
    if *done {
        return;
    }
    tasks.remove(PresentTask::FILE_WIDGET);
    *done = true;
}
