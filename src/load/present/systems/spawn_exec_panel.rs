use bevy::prelude::*;
use snd_editor::elements::exec_panel::exec_panel;
use snd_graph::exec::ExecutionState;

use crate::load::present::PresentTask;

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
