use bevy::prelude::*;
use snd_app::AppState;

use super::sync::sync_conflict_panel;

pub struct ConflictPanelPlugin;

impl Plugin for ConflictPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            sync_conflict_panel.run_if(in_state(AppState::Running)),
        );
    }
}
