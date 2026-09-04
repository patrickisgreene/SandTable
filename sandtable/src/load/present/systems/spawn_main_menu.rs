use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_main_menu(mut done: Local<bool>, mut tasks: ResMut<PresentTask>) {
    if *done {
        return;
    }
    tasks.remove(PresentTask::MAIN_MENU);
    *done = true;
}
