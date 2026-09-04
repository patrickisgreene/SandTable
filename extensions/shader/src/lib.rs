//! Shader Graph Type registration and its WESL-oriented port types.

mod compiler;
mod emit;
pub mod nodes;
mod types;

use bevy::prelude::*;
pub use compiler::*;
use snd_exec::{GraphExecutionKind, RegisterGraphExecutionExt};
use snd_graph::{GraphTypeSystem, RegisterGraphTypeExt};
pub use types::*;

/// Registers the built-in Shader Graph Type.
///
/// Shader graphs compile to stage artifacts; they are never directly executed.
pub struct ShaderPlugin;

impl Plugin for ShaderPlugin {
    fn build(&self, app: &mut App) {
        app.register_graph_type::<ShaderTypeSystem>()
            .register_graph_execution(ShaderTypeSystem::ID, GraphExecutionKind::Compile)
            .register_type::<Stage>()
            .register_type::<ShaderDiagnostic>()
            .register_type::<ShaderBinding>()
            .register_type::<ShaderStageArtifact>()
            .add_plugins(nodes::ShaderNodesPlugin);
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        app.register_graph_compiler(ShaderTypeSystem::ID, ShaderCompiler::new(registry));
    }
}
