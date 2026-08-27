use bevy::prelude::*;
use snd_file::SndContents;

use crate::app::{
    core::{WorkspaceGraph, WorkspaceHandle, WorkspaceRef},
    load::populate::PopulateTask,
};

pub fn spawn_graphs(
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
        for graph in file.graph.keys() {
            if let Ok(state) = file.graph.current_revision_state(*graph) {
                commands.spawn(WorkspaceGraph {
                    id: *graph,
                    label: state
                        .attributes
                        .get("label")
                        .map(|x| x.clone().unwrap_string())
                        .unwrap_or_else(|| graph.to_string())
                        .into(),
                    reference: WorkspaceRef::Local,
                    ..Default::default()
                });
            }
        }
        tasks.remove(PopulateTask::GRAPHS);
        *done = true;
    }
}
