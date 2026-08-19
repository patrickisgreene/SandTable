use bevy::prelude::*;
use sndfile::SndContents;

use crate::{
    core::{WorkspaceHandle, WorkspaceProfile, WorkspaceRef},
    load::populate::PopulateTask,
};

pub fn spawn_executions(
    mut commands: Commands,
    mut tasks: ResMut<PopulateTask>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
) {
    if let Some(file) = files.get(&**handle) {
        for execution in file.executions.keys() {
            if let Ok(state) = file.executions.current_revision_state(*execution) {
                commands.spawn(WorkspaceProfile {
                    id:        *execution,
                    label:     state
                        .attributes
                        .get("label")
                        .map(|x| x.clone().unwrap_string())
                        .unwrap_or_else(|| execution.to_string())
                        .into(),
                    reference: WorkspaceRef::Local,
                });
            }
        }
        tasks.remove(PopulateTask::EXECUTIONS);
    }
}
