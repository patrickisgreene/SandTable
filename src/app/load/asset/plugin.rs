use bevy::prelude::*;

use super::systems;
use crate::app::load::LoadState;

pub struct LoadAssetPlugin;

impl Plugin for LoadAssetPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(LoadState::Asset), systems::spawn_asset)
            .add_systems(
                Update,
                systems::check_asset.run_if(in_state(LoadState::Asset)),
            );
    }
}
