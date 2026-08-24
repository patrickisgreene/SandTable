use bevy::prelude::*;

use crate::{execution::ExecutionState, load::present::PresentTask, widgets::exec_panel::exec_panel};

pub fn spawn_exec_panel(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PresentTask>,
    state: Res<ExecutionState>,
) {
    if *done {
        return;
    }

    commands.spawn_scene(exec_panel(&state));
    tasks.remove(PresentTask::EXEC_PANEL);
    *done = true;
}
