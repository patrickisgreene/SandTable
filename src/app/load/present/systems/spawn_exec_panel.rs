use bevy::prelude::*;

use crate::{
    app::load::present::PresentTask, elements::exec_panel::exec_panel, exec::ExecutionState,
};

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
