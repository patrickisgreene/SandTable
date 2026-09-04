mod spawn_interface_layout;

use bevy::prelude::*;
pub use spawn_interface_layout::*;

use super::LayoutTask;
use crate::load::LoadState;

pub fn begin_layout(mut commands: Commands) { commands.insert_resource(LayoutTask::all()); }

pub fn finish_layout(
    mut commands: Commands,
    mut state: ResMut<NextState<LoadState>>,
    tasks: Res<LayoutTask>,
) {
    if tasks.is_empty() {
        commands.remove_resource::<LayoutTask>();
        state.set(LoadState::Present);
    }
}
