use bevy::prelude::*;

use crate::{AppState, CliArgs, core::WorkspacePath};

pub struct SandTablePlugin {
    pub args: CliArgs,
}

impl Plugin for SandTablePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>();
        if let Some(file) = self.args.file.as_ref() {
            app.insert_resource(WorkspacePath(file.into()));
        }
    }
}
