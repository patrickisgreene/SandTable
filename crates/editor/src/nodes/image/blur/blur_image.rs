use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_graph::{
    ExecutionKind, GpuDispatchSpec, GpuExecute, NodeSpec, NodeStyle, PortDescriptor, Ports,
    ReflectGpuExecute, ReflectNodeSpec,
    exec::{ExecutionError, PortValues, input_image},
    types::{PortType, Type},
};

/// This node's own bundled compute shader -- a fixed-radius box blur, embedded into the binary
/// (see `NodesPlugin::build`'s `embedded_asset!` call) rather than loaded from disk like
/// `nodes::compute_shader::ComputeShader`'s user-supplied one. Matches the same fixed dispatch
/// contract every `GpuExecute` node shares -- see `ComputeShader`'s doc comment.
const BLUR_SHADER_PATH: &str = "embedded://snd_editor/nodes/image/blur/blur.wgsl";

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
            PortDescriptor::input(PortType::exact(Type::Image)),
        );
        ports.insert(
            "output".into(),
            PortDescriptor::output(PortType::exact(Type::Image)),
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
