mod constant;
mod math_operation;

use bevy::prelude::*;
pub use constant::*;
pub use math_operation::*;

pub struct NodesPlugin;

impl Plugin for NodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<MathOperation>()
            .register_type::<Constant>();
    }
}
