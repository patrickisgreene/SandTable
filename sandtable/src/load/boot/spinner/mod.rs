use bevy::{asset::embedded_asset, prelude::*};

mod material;

pub use material::*;

pub struct GraphSpinnerPlugin;

impl Plugin for GraphSpinnerPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./shader.wgsl");
        app.add_plugins(UiMaterialPlugin::<GraphSpinner>::default());
    }
}
