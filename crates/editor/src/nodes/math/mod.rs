mod operation;

use bevy::prelude::*;
pub use operation::*;

pub struct MathNodesPlugin;

impl Plugin for MathNodesPlugin {
    fn build(&self, app: &mut App) { app.register_type::<MathOperation>(); }
}
