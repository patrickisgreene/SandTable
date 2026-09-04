use bevy::prelude::*;
use snd_app::core::{ActiveProfileSettings, WorkspaceActiveProfile, WorkspaceHandle};
use snd_file::SndContents;

use crate::load::configure::ConfigureTask;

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
        let active_profile = state
            .entries
            .get("active_profile")
            .and_then(|x| x.as_uuid());
        commands.insert_resource(WorkspaceActiveProfile(active_profile));
        commands.insert_resource(ActiveProfileSettings::resolve(file, active_profile));
        tasks.remove(ConfigureTask::PROFILE);
        *done = true;
    }
}
