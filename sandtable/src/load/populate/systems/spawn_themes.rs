use bevy::prelude::*;
use snd_app::core::{WorkspaceHandle, WorkspaceRef, WorkspaceTheme};
use snd_file::SndContents;

use crate::load::populate::PopulateTask;

pub fn spawn_themes(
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
        for theme in file.themes.keys() {
            if let Ok(state) = file.themes.current_revision_state(*theme) {
                commands.spawn(WorkspaceTheme {
                    id: *theme,
                    label: state
                        .attributes
                        .get("label")
                        .and_then(|x| x.as_str().map(str::to_string))
                        .unwrap_or_else(|| theme.to_string())
                        .into(),
                    reference: WorkspaceRef::Local,
                    ..Default::default()
                });
            }
        }
        tasks.remove(PopulateTask::THEMES);
        *done = true;
    }
}
