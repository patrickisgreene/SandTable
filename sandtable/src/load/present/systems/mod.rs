mod spawn_active_graph;
mod spawn_camera;
mod spawn_file_widget;
mod spawn_grid;
mod spawn_links_background;
mod spawn_main_menu;
mod spawn_registered_panels;
mod spawn_variables;

use bevy::prelude::*;
use snd_app::AppState;
pub use spawn_active_graph::*;
pub use spawn_camera::*;
pub use spawn_file_widget::*;
pub use spawn_grid::*;
pub use spawn_links_background::*;
pub use spawn_main_menu::*;
pub use spawn_registered_panels::*;
pub use spawn_variables::*;

use super::PresentTask;

pub fn begin_present(mut commands: Commands) { commands.insert_resource(PresentTask::all()); }

pub fn finish_present(
    mut commands: Commands,
    mut state: ResMut<NextState<AppState>>,
    tasks: Res<PresentTask>,
) {
    if tasks.is_empty() {
        commands.remove_resource::<PresentTask>();
        state.set(AppState::Running);
    }
}
