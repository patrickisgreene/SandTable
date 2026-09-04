use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues, input_image};
use snd_graph::{
    GpuDispatchSpec, GpuExecute, NodeExecutionMode, NodeSpec, NodeStyle, PortDescriptor, Ports,
    ReflectGpuExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

/// This node's own bundled compute shader -- a fixed-radius box blur, embedded into the binary
/// (see `NodesPlugin::build`'s `embedded_asset!` call) rather than loaded from disk like
/// `nodes::compute_shader::ComputeShader`'s user-supplied one. Matches the same fixed dispatch
/// contract every `GpuExecute` node shares -- see `ComputeShader`'s doc comment.
const BLUR_SHADER_PATH: &str = "embedded://snd_system/nodes/image/blur/blur.wgsl";

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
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

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Gpu }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "input".into(),
            PortDescriptor::input(PortType::exact(Type::Image)),
        );
        ports.insert(
            "radius".into(),
            PortDescriptor::input(PortType::exact(Type::U64)),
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
        let mut dispatch = GpuDispatchSpec::unary(
            asset_server.load(BLUR_SHADER_PATH),
            input_image(inputs, "input")?,
        );
        dispatch.parameters[0] = match snd_exec::input(inputs, "radius")? {
            snd_exec::PlainValue::Uint(value) => *value,
            snd_exec::PlainValue::Uint64(value) => (*value).min(u32::MAX as u64) as u32,
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: "'radius' must be an unsigned integer".into(),
                });
            },
        };
        Ok(dispatch)
    }
}
