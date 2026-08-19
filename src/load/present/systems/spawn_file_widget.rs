use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_file_widget(mut tasks: ResMut<PresentTask>) { tasks.remove(PresentTask::FILE_WIDGET); }
