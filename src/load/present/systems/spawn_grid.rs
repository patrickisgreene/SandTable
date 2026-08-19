use bevy::prelude::*;

use crate::load::present::PresentTask;

pub fn spawn_grid(mut tasks: ResMut<PresentTask>) { tasks.remove(PresentTask::GRID); }
