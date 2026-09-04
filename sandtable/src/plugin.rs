use bevy::prelude::*;
use snd_app::{
    AppState, CliArgs, RunningState,
    core::{WorkspacePath, themes::SystemThemePreference},
};

pub struct SandTablePlugin {
    pub args: CliArgs,
}

impl Plugin for SandTablePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_sub_state::<RunningState>()
            .init_resource::<SystemThemePreference>()
            .register_type::<snd_app::core::VariableId>()
            .register_type::<snd_app::core::VariableTypeId>();
        app.insert_resource(self.args.clone());
        if let Some(file) = self.args.file() {
            app.insert_resource(WorkspacePath(file));
        }
        app.add_plugins(bevy_inspector_egui::bevy_egui::EguiPlugin::default());
        app.add_plugins(bevy_inspector_egui::quick::WorldInspectorPlugin::new());
    }
}
