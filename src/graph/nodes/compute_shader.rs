use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    exec::{ExecutionError, PortValues, input_image, input_shader},
    graph::{
        node::{
            ExecutionKind, GpuDispatchSpec, GpuExecute, NodeSpec, NodeStyle, PortDescriptor,
            PortDirection, Ports, ReflectGpuExecute, ReflectNodeSpec,
        },
        types::{AssetType, PrimitiveType, Type},
    },
};

/// Runs a user-supplied compute shader (see `nodes::load_asset::LoadAsset`, loading with
/// `LoadAssetKind::Shader`) against an input image, producing a new image the same size. The
/// shader must match the fixed contract every `GpuExecute` node in this app shares -- a sampled
/// `texture_2d<f32>` input at binding 0 (read with `textureLoad`, not `textureSample` -- compute
/// shaders have no implicit derivatives) and a write-only `texture_storage_2d<rgba8unorm, write>`
/// output at binding 1, both in bind group 0, entry point `"main"`, `@workgroup_size(8, 8, 1)` --
/// see `exec::gpu` for where that contract is enforced, and `nodes::blur_image`'s `blur.wgsl` for
/// an example shader that satisfies it.
#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, GpuExecute)]
pub struct ComputeShader;

impl NodeSpec for ComputeShader {
    fn category(&self) -> Option<SmolStr> { Some("Image".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            push_targetable: true,
            ..Default::default()
        }
    }

    fn execution_kind(&self) -> ExecutionKind { ExecutionKind::Gpu }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "shader".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Shader)),
                direction: PortDirection::Input,
            },
        );
        ports.insert(
            "input".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Image)),
                direction: PortDirection::Input,
            },
        );
        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Image)),
                direction: PortDirection::Output,
            },
        );
        ports
    }
}

impl GpuExecute for ComputeShader {
    fn prepare(
        &self,
        inputs: &PortValues,
        _asset_server: &AssetServer,
    ) -> Result<GpuDispatchSpec, ExecutionError> {
        Ok(GpuDispatchSpec {
            shader: input_shader(inputs, "shader")?,
            input:  input_image(inputs, "input")?,
        })
    }
}
