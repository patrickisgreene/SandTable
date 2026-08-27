use bevy::prelude::*;
use snd_file::SndContents;

use crate::app::{
    core::{WorkspaceHandle, WorkspaceProfile, WorkspaceRef},
    load::populate::PopulateTask,
};

pub fn spawn_profiles(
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
        for profile in file.profiles.keys() {
            if let Ok(state) = file.profiles.current_revision_state(*profile) {
                commands.spawn(WorkspaceProfile {
                    id: *profile,
                    label: state
                        .attributes
                        .get("label")
                        .map(|x| x.clone().unwrap_string())
                        .unwrap_or_else(|| profile.to_string())
                        .into(),
                    reference: WorkspaceRef::Local,
                    ..Default::default()
                });
            }
        }
        tasks.remove(PopulateTask::PROFILES);
        *done = true;
    }
}
