mod constant;
mod log_value;
mod math_operation;
mod path_exists;
mod read_file;
mod sleep;
mod str_contains;
mod subgraph;
mod text_note;
mod to_string;
mod variable;
mod write_file;

use bevy::prelude::*;
pub use constant::*;
pub use log_value::*;
pub use math_operation::*;
pub use path_exists::*;
pub use read_file::*;
pub use sleep::*;
use sndfile::GraphNodeId;
pub use str_contains::*;
pub use subgraph::*;
use text_note::sync_note_text;
pub use text_note::*;
pub use to_string::*;
pub use variable::*;
pub use write_file::*;

pub struct NodesPlugin;

impl Plugin for NodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<MathOperation>()
            .register_type::<Constant>()
            .register_type::<ConstantKind>()
            .register_type::<StrContains>()
            .register_type::<PathExists>()
            .register_type::<ReadTextFile>()
            .register_type::<VariableInput>()
            .register_type::<VariableOutput>()
            .register_type::<TextNote>()
            .register_type::<GraphNodeId>()
            .register_type::<Subgraph>()
            .register_type::<SubgraphInput>()
            .register_type::<SubgraphOutput>()
            .register_type::<WriteFile>()
            .register_type::<LogValue>()
            .register_type::<Sleep>()
            .register_type::<to_string::ToString>()
            .add_systems(Update, sync_note_text);
    }
}
