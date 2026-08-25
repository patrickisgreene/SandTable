use bevy::prelude::*;

use super::systems;
use crate::app::load::LoadState;

pub struct LoadConfigurePlugin;

impl Plugin for LoadConfigurePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Configure), systems::begin_configure);
        app.add_systems(
            Update,
            (
                // `configure_theme` resolves the active profile's `"theme"` attribute, so it must
                // run after `configure_profile` has populated `WorkspaceActiveProfile`.
                systems::configure_profile,
                systems::configure_theme,
                systems::configure_graph,
                systems::configure_references,
                systems::configure_variables,
                systems::finish_configure,
            )
                .chain()
                .run_if(in_state(LoadState::Configure)),
        );
    }
}
