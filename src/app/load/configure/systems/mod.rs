mod configure_graph;
mod configure_profile;
mod configure_references;
mod configure_theme;
mod configure_variables;

use bevy::prelude::*;
pub use configure_graph::*;
pub use configure_profile::*;
pub use configure_references::*;
pub use configure_theme::*;
pub use configure_variables::*;

use super::ConfigureTask;
use crate::app::load::LoadState;

pub fn begin_configure(mut commands: Commands) { commands.insert_resource(ConfigureTask::all()); }

pub fn finish_configure(
    mut commands: Commands,
    mut state: ResMut<NextState<LoadState>>,
    tasks: Res<ConfigureTask>,
) {
    if tasks.is_empty() {
        commands.remove_resource::<ConfigureTask>();
        state.set(LoadState::Present);
    }
}
