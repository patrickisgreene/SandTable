use bevy::prelude::*;
use sndfile::SndContents;

use crate::{
    core::{WorkspaceActiveGraph, WorkspaceHandle},
    load::configure::ConfigureTask,
};

pub fn configure_graph(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<ConfigureTask>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
) {
    if *done {
        return;
    }
    if let Some(file) = files.get(&**handle) {
        let state = file.properties.state();
        let active_theme = state
            .entries
            .get("active_graph")
            .map(|x| x.clone().unwrap_uuid());
        commands.insert_resource(WorkspaceActiveGraph(active_theme));
        tasks.remove(ConfigureTask::ACTIVE_GRAPH);
        *done = true;
    }
}
