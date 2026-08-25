mod spawn_executions;
mod spawn_graphs;
mod spawn_profiles;
mod spawn_reference_files;
mod spawn_themes;

use bevy::prelude::*;
pub use spawn_executions::*;
pub use spawn_graphs::*;
pub use spawn_profiles::*;
pub use spawn_reference_files::*;
pub use spawn_themes::*;

use super::PopulateTask;
use crate::app::load::LoadState;

pub fn begin_populate(mut commands: Commands) { commands.insert_resource(PopulateTask::all()); }

pub fn finish_populate(
    mut commands: Commands,
    mut state: ResMut<NextState<LoadState>>,
    tasks: Res<PopulateTask>,
) {
    if tasks.is_empty() {
        commands.remove_resource::<PopulateTask>();
        state.set(LoadState::Layout);
    }
}
