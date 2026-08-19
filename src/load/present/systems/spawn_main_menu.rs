use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_main_menu(mut tasks: ResMut<PresentTask>) { tasks.remove(PresentTask::MAIN_MENU); }
