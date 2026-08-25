use bevy::prelude::*;

use super::sync::{sync_breadcrumb, sync_breadcrumb_dirty, sync_breadcrumb_filename};
use crate::app::{AppState, core::SubgraphBreadcrumb};

pub struct BreadcrumbPlugin;

impl Plugin for BreadcrumbPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SubgraphBreadcrumb>();

        // The breadcrumb only ever exists once `AppState::Running` is reached (see
        // `load::present::systems::spawn_file_widget`), same gating as `FilePanelPlugin`'s own
        // systems.
        app.add_systems(
            Update,
            (
                sync_breadcrumb,
                sync_breadcrumb_dirty,
                sync_breadcrumb_filename,
            )
                .run_if(in_state(AppState::Running)),
        );
    }
}
