use bevy::prelude::*;
use snd_file::SndContents;

use crate::app::{
    core::{WorkspaceHandle, WorkspaceReferenceFile},
    load::populate::PopulateTask,
};

pub fn spawn_reference_files(
    mut done: Local<bool>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut tasks: ResMut<PopulateTask>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
) {
    if *done {
        return;
    }
    if let Some(file) = files.get(&**handle) {
        let state = file.linked_files.state();
        for (id, path) in state.entries.iter() {
            commands.spawn(WorkspaceReferenceFile {
                id:     *id,
                handle: assets.load(path.to_string_lossy().to_string()),
            });
        }
        tasks.remove(PopulateTask::REFERENCE_FILES);
        *done = true;
    }
}
