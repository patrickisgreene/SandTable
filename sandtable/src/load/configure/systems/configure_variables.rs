use bevy::prelude::*;
use snd_app::core::{Variables, WorkspaceHandle};
use snd_file::SndContents;

use crate::load::configure::ConfigureTask;

/// Seeds the shared pool from the dedicated Variables storage domain.
pub fn configure_variables(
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
        commands.insert_resource(Variables::from_storage(file.variables.entries()));
        tasks.remove(ConfigureTask::VARIABLES);
        *done = true;
    }
}
