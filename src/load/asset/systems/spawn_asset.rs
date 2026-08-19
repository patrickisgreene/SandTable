use bevy::prelude::*;
use sndfile::SndContents;

use crate::core::{WorkspaceHandle, WorkspacePath};

pub fn spawn_asset(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut files: ResMut<Assets<SndContents>>,
    path: Option<Res<WorkspacePath>>,
) {
    if let Some(path) = path {
        let Some(file_name) = path.file_name() else {
            warn!("Failed to get filename of workspace file");
            return;
        };
        let asset_path = file_name.to_string_lossy().to_string();
        commands.insert_resource(WorkspaceHandle(assets.load(asset_path)));
    } else {
        commands.insert_resource(WorkspaceHandle(files.add(SndContents::default())));
    }
}
