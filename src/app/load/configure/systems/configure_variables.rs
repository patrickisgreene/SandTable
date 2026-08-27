use bevy::prelude::*;
use snd_file::SndContents;

use crate::{
    app::{core::WorkspaceHandle, load::configure::ConfigureTask},
    elements::variables::Variables,
};

/// Seeds the [`Variables`] resource from whatever the file's own properties store already has
/// (see [`Variables::from_properties`]) -- the load-time counterpart to
/// `widgets::variables::sync::sync_variables_to_properties`, which keeps that store in step with
/// `Variables` from then on.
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
        commands.insert_resource(Variables::from_properties(file.properties.entries()));
        tasks.remove(ConfigureTask::VARIABLES);
        *done = true;
    }
}
