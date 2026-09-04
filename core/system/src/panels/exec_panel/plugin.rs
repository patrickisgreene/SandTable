//! Execution-panel synchronization plugin.
use bevy::prelude::*;
use snd_app::{AppState, RunningState};

use super::sync::{
    reset_edit_appearance, sync_exec_panel, sync_panel_running_state, sync_run_button_gating,
};

pub struct ExecPanelPlugin;

impl Plugin for ExecPanelPlugin {
    fn build(&self, app: &mut App) {
        // The pill only ever exists once `AppState::Running` is reached (see
        // `load::present::systems::spawn_exec_panel`), same gating as `NodePlugin`'s systems.
        app.add_systems(
            Update,
            (
                sync_exec_panel,
                sync_panel_running_state,
                sync_run_button_gating,
            )
                .run_if(in_state(AppState::Running)),
        );
        // Reset borders/button immediately on entering Edit to avoid a one-frame flash of the
        // previous state's colors (yellow/red/green).
        app.add_systems(
            OnEnter(RunningState::Edit),
            reset_edit_appearance.run_if(in_state(AppState::Running)),
        );
    }
}
