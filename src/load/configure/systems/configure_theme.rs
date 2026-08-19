use bevy::{
    feathers::{dark_theme::create_dark_theme, theme::UiTheme},
    prelude::*,
};
use sndfile::SndContents;

use crate::{
    core::{WorkspaceActiveTheme, WorkspaceHandle},
    load::configure::ConfigureTask,
};

pub fn configure_theme(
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
            .get("active_theme")
            .map(|x| x.clone().unwrap_string().into());
        commands.insert_resource(WorkspaceActiveTheme(active_theme));

        // TODO: Actually seed the theme based on the selected theme.
        //       for now simply use the feathers default theme.
        commands.insert_resource(UiTheme(create_dark_theme()));
        tasks.remove(ConfigureTask::THEME);
        *done = true;
    }
}
