mod sleep;

use bevy::prelude::*;
pub use sleep::*;

pub struct ProcessNodesPlugin;

impl Plugin for ProcessNodesPlugin {
    fn build(&self, app: &mut App) { app.register_type::<Delay>(); }
}
