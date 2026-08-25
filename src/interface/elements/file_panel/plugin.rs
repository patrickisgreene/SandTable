use bevy::prelude::*;

use super::{
    ActivePanel,
    menu::{FileMenuOpen, sync_file_menu},
    sync::sync_active_panel,
};
use crate::app::AppState;

pub struct FilePanelPlugin;

impl Plugin for FilePanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActivePanel>();
        app.init_resource::<FileMenuOpen>();

        // The header only ever exists once `AppState::Running` is reached (see
        // `load::present::systems::spawn_file_widget`), same gating as `NodePlugin`'s systems.
        app.add_systems(
            Update,
            (sync_active_panel, sync_file_menu).run_if(in_state(AppState::Running)),
        );
    }
}
