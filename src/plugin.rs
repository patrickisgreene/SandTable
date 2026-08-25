use bevy::prelude::*;

use crate::app::{AppState, CliArgs, RunningState, core::WorkspacePath};

pub struct SandTablePlugin {
    pub args: CliArgs,
}

impl Plugin for SandTablePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>().add_sub_state::<RunningState>();
        app.insert_resource(self.args.clone());
        if let Some(file) = self.args.file.as_ref() {
            app.insert_resource(WorkspacePath(file.into()));
        }
    }
}
