use bevy::prelude::*;

use super::sync::sync_exec_panel;
use crate::app::AppState;

pub struct ExecPanelPlugin;

impl Plugin for ExecPanelPlugin {
    fn build(&self, app: &mut App) {
        // The pill only ever exists once `AppState::Running` is reached (see
        // `load::present::systems::spawn_exec_panel`), same gating as `NodePlugin`'s systems.
        app.add_systems(Update, sync_exec_panel.run_if(in_state(AppState::Running)));
    }
}
