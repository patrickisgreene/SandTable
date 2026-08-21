mod spawn_active_graph;
mod spawn_camera;
mod spawn_execution_widget;
mod spawn_file_widget;
mod spawn_grid;
mod spawn_links_background;
mod spawn_main_menu;
mod spawn_variables;

use bevy::prelude::*;
pub use spawn_active_graph::*;
pub use spawn_camera::*;
pub use spawn_execution_widget::*;
pub use spawn_file_widget::*;
pub use spawn_grid::*;
pub use spawn_links_background::*;
pub use spawn_main_menu::*;
pub use spawn_variables::*;

use super::PresentTask;
use crate::AppState;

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
