use bevy::prelude::*;

use super::sync::{sync_revision_rows, sync_revisions_panel_visibility};
use crate::app::AppState;

pub struct RevisionsPlugin;

impl Plugin for RevisionsPlugin {
    fn build(&self, app: &mut App) {
        // The panel only ever exists once `AppState::Running` is reached (see
        // `load::present::systems::spawn_file_widget`), same gating as `FilePanelPlugin`'s own
        // systems.
        app.add_systems(
            Update,
            (sync_revisions_panel_visibility, sync_revision_rows)
                .run_if(in_state(AppState::Running)),
        );
    }
}
