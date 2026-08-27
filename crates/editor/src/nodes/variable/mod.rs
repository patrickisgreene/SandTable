mod variable_input;
mod variable_output;

use bevy::prelude::*;
pub use variable_input::*;
pub use variable_output::*;

pub struct VariableNodesPlugin;

impl Plugin for VariableNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<VariableInput>()
            .register_type::<VariableOutput>();
    }
}
