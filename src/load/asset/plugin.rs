use bevy::prelude::*;

use super::systems;
use crate::{core::WorkspacePath, load::LoadState};

pub struct LoadAssetPlugin;

impl Plugin for LoadAssetPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(LoadState::Asset),
            systems::spawn_asset.run_if(resource_exists::<WorkspacePath>),
        )
        .add_systems(
            Update,
            systems::check_asset.run_if(in_state(LoadState::Asset)),
        );
    }
}
