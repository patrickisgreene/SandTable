use bevy::prelude::*;

use super::systems;
use crate::load::LoadState;

pub struct LoadConfigurePlugin;

impl Plugin for LoadConfigurePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Configure), systems::begin_configure);
        app.add_systems(
            Update,
            (
                (
                    systems::configure_theme,
                    systems::configure_profile,
                    systems::configure_graph,
                    systems::configure_references,
                ),
                systems::finish_configure,
            )
                .chain()
                .run_if(in_state(LoadState::Configure)),
        );
    }
}
