use bevy::prelude::*;
use snd_app::core::WorkspacePath;
use snd_editor::elements::file_panel::{dropdown_backdrop, file_menu_backdrop, file_panel};

use crate::load::present::PresentTask;

pub fn spawn_file_widget(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PresentTask>,
    workspace_path: Option<Res<WorkspacePath>>,
) {
    if *done {
        return;
    }

    let filename = workspace_path
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "Untitled".into());

    commands.spawn_scene(dropdown_backdrop());
    commands.spawn_scene(file_menu_backdrop());
    commands.spawn_scene(file_panel(filename));
    tasks.remove(PresentTask::FILE_WIDGET);
    *done = true;
}
