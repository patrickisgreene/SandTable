use bevy::prelude::*;
use snd_file::SndContents;

use crate::app::{
    core::{WorkspaceActiveProfile, WorkspaceHandle},
    load::configure::ConfigureTask,
};

pub fn configure_profile(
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
            .get("active_profile")
            .map(|x| x.clone().unwrap_uuid());
        commands.insert_resource(WorkspaceActiveProfile(active_theme));
        tasks.remove(ConfigureTask::PROFILE);
        *done = true;
    }
}
