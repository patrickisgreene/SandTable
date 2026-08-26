use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    exec::{ExecutionError, PortValues, input_image},
    graph::{
        node::{
            ExecutionKind, GpuDispatchSpec, GpuExecute, NodeSpec, NodeStyle, PortDescriptor,
            PortDirection, Ports, ReflectGpuExecute, ReflectNodeSpec,
        },
        types::{AssetType, PrimitiveType, Type},
    },
};

/// This node's own bundled compute shader -- a fixed-radius box blur, embedded into the binary
/// (see `NodesPlugin::build`'s `embedded_asset!` call) rather than loaded from disk like
/// `nodes::compute_shader::ComputeShader`'s user-supplied one. Matches the same fixed dispatch
/// contract every `GpuExecute` node shares -- see `ComputeShader`'s doc comment.
const BLUR_SHADER_PATH: &str = "embedded://sandtable/graph/nodes/blur.wgsl";

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, GpuExecute)]
pub struct BlurImage;

impl NodeSpec for BlurImage {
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

impl GpuExecute for BlurImage {
    fn prepare(
        &self,
        inputs: &PortValues,
        asset_server: &AssetServer,
    ) -> Result<GpuDispatchSpec, ExecutionError> {
        Ok(GpuDispatchSpec {
            shader: asset_server.load(BLUR_SHADER_PATH),
            input:  input_image(inputs, "input")?,
        })
    }
}
