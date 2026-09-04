mod branch;
mod merge_flow;
mod on_run;

use bevy::prelude::*;
pub use branch::*;
pub use merge_flow::*;
pub use on_run::*;

pub struct FlowNodesPlugin;

impl Plugin for FlowNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<OnRun>()
            .register_type::<Branch>()
            .register_type::<MergeFlow>();
    }
}
