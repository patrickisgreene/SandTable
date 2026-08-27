mod compute_shader;
mod console;
mod constant;
mod filesystem;
mod image;
mod load_asset;
mod math;
mod mesh;
mod process;
mod shape_constant;
mod string;
pub mod subgraph;
mod utility;
pub mod variable;

use bevy::prelude::*;
pub use compute_shader::*;
pub use constant::*;
pub use filesystem::*;
pub use image::*;
pub use load_asset::*;
pub use shape_constant::*;
use snd_file::GraphNodeId;

pub struct NodesPlugin;

impl Plugin for NodesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            math::MathNodesPlugin,
            mesh::MeshNodesPlugin,
            string::StringNodesPlugin,
            image::ImageNodesPlugin,
            variable::VariableNodesPlugin,
            filesystem::FilesystemNodesPlugin,
            process::ProcessNodesPlugin,
            console::ConsoleNodesPlugin,
            utility::UtilityNodesPlugin,
        ));
        app.register_type::<Constant>()
            .register_type::<ConstantKind>()
            .register_type::<GraphNodeId>()
            .register_type::<LoadAsset>()
            .register_type::<LoadAssetKind>()
            .register_type::<ShapeConstant>()
            .register_type::<ShapeFamily>()
            .register_type::<ComputeShader>();
    }
}
