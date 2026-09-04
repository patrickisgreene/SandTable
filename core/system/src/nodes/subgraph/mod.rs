mod input;
mod output;
mod subgraph;

use bevy::prelude::*;
pub use input::*;
pub use output::*;
pub use subgraph::*;

pub struct SubgraphNodesPlugin;

impl Plugin for SubgraphNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Subgraph>()
            .register_type::<SubgraphInput>()
            .register_type::<SubgraphOutput>();
    }
}
