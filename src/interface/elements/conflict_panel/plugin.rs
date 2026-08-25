use bevy::prelude::*;

use super::sync::sync_conflict_panel;
use crate::app::AppState;

pub struct ConflictPanelPlugin;

impl Plugin for ConflictPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            sync_conflict_panel.run_if(in_state(AppState::Running)),
        );
    }
}
