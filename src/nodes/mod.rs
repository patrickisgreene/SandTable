mod constant;
mod math_operation;
mod path_exists;
mod read_file;
mod str_contains;
mod variable_input;
mod variable_output;

use bevy::prelude::*;
pub use constant::*;
pub use math_operation::*;
pub use path_exists::*;
pub use read_file::*;
pub use str_contains::*;
pub use variable_input::*;
pub use variable_output::*;

pub struct NodesPlugin;

impl Plugin for NodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<MathOperation>()
            .register_type::<Constant>()
            .register_type::<StrContains>()
            .register_type::<PathExists>()
            .register_type::<ReadTextFile>()
            .register_type::<VariableInput>()
            .register_type::<VariableOutput>();
    }
}
