use bevy::prelude::*;
use snd_app::core::{WorkspaceExecution, WorkspaceHandle, WorkspaceRef};
use snd_file::SndContents;

use crate::load::populate::PopulateTask;

pub fn spawn_executions(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PopulateTask>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
) {
    if *done {
        return;
    }
    if let Some(file) = files.get(&**handle) {
        for execution in file.executions.keys() {
            if let Ok(state) = file.executions.current_revision_state(*execution) {
                commands.spawn(WorkspaceExecution {
                    id: *execution,
                    label: state
                        .attributes
                        .get("label")
                        .and_then(|x| x.as_str().map(str::to_string))
                        .unwrap_or_else(|| execution.to_string())
                        .into(),
                    reference: WorkspaceRef::Local,
                    ..Default::default()
                });
            }
        }
        tasks.remove(PopulateTask::EXECUTIONS);
        *done = true;
    }
}
