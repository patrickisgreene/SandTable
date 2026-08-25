mod spawn_exec_dock;
mod spawn_file_dock;
mod spawn_menu_dock;
mod spawn_vars_dock;

use bevy::prelude::*;
pub use spawn_exec_dock::*;
pub use spawn_file_dock::*;
pub use spawn_menu_dock::*;
pub use spawn_vars_dock::*;

use super::LayoutTask;
use crate::app::load::LoadState;

pub fn begin_layout(mut commands: Commands) { commands.insert_resource(LayoutTask::all()); }

pub fn finish_layout(
    mut commands: Commands,
    mut state: ResMut<NextState<LoadState>>,
    tasks: Res<LayoutTask>,
) {
    if tasks.is_empty() {
        commands.remove_resource::<LayoutTask>();
        state.set(LoadState::Configure);
    }
}
