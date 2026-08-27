mod blur_image;
mod compute_shader;
mod constant;
mod load_asset;
mod log_value;
mod math_operation;
mod mesh_from_shape;
mod path_exists;
mod preview_image;
mod preview_mesh;
mod read_file;
mod shape_constant;
mod sleep;
mod str_contains;
mod subgraph;
mod text_note;
mod to_string;
mod variable;
mod write_file;

use bevy::{asset::embedded_asset, prelude::*};
pub use blur_image::*;
pub use compute_shader::*;
pub use constant::*;
pub use load_asset::*;
pub use log_value::*;
pub use math_operation::*;
pub use mesh_from_shape::*;
pub use path_exists::*;
use preview_image::sync_preview_image;
pub use preview_image::*;
pub use preview_mesh::*;
use preview_mesh::{
    despawn_orphaned_preview_mesh_rigs, spawn_preview_mesh_rigs, sync_preview_mesh,
};
pub use read_file::*;
pub use shape_constant::*;
pub use sleep::*;
use snd_file::GraphNodeId;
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
        embedded_asset!(app, "./blur.wgsl");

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
            .register_type::<LoadAsset>()
            .register_type::<LoadAssetKind>()
            .register_type::<MeshFromShape>()
            .register_type::<PreviewImage>()
            .register_type::<PreviewMesh>()
            .register_type::<ShapeConstant>()
            .register_type::<ShapeFamily>()
            .register_type::<BlurImage>()
            .register_type::<ComputeShader>()
            .add_systems(
                Update,
                (
                    sync_note_text,
                    sync_preview_image,
                    spawn_preview_mesh_rigs,
                    despawn_orphaned_preview_mesh_rigs,
                    sync_preview_mesh,
                ),
            );
    }
}
