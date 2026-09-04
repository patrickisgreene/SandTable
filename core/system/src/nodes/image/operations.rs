use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues, input, input_image};
use snd_graph::{
    GpuDispatchSpec, GpuExecute, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectGpuExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

const RESIZE_SHADER: &str = "embedded://snd_system/nodes/image/operations/resize.wgsl";
const CROP_SHADER: &str = "embedded://snd_system/nodes/image/operations/crop.wgsl";
const COMPOSITE_SHADER: &str = "embedded://snd_system/nodes/image/operations/composite.wgsl";
const COLOR_ADJUST_SHADER: &str = "embedded://snd_system/nodes/image/operations/color_adjust.wgsl";

fn image_ports(extra: &[(&str, Type)], two_images: bool) -> Ports {
    std::iter::once((
        "input".into(),
        PortDescriptor::input(PortType::exact(Type::Image)),
    ))
    .chain(two_images.then_some((
        "foreground".into(),
        PortDescriptor::input(PortType::exact(Type::Image)),
    )))
    .chain(
        extra
            .iter()
            .map(|(n, t)| ((*n).into(), PortDescriptor::input(PortType::exact(*t)))),
    )
    .chain(std::iter::once((
        "output".into(),
        PortDescriptor::output(PortType::exact(Type::Image)),
    )))
    .collect()
}
fn u32_input(i: &PortValues, name: &str) -> Result<u32, ExecutionError> {
    match input(i, name)? {
        PlainValue::Uint(v) => Ok(*v),
        PlainValue::Uint64(v) => u32::try_from(*v).map_err(|_| ExecutionError::NodeFailed {
            message: format!("'{name}' exceeds U32"),
        }),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{name}' must be unsigned"),
        }),
    }
}
fn f32_input(i: &PortValues, name: &str) -> Result<f32, ExecutionError> {
    match input(i, name)? {
        PlainValue::Float(v) => Ok(*v),
        PlainValue::Double(v) => Ok(*v as f32),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{name}' must be a float"),
        }),
    }
}
macro_rules! gpu_node {
    ($name:ident,$ports:expr,$prepare:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, GpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("Image/Process".into()) }

            fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Gpu }

            fn ports(&self) -> Ports { $ports }
        }
        impl GpuExecute for $name {
            fn prepare(
                &self,
                i: &PortValues,
                a: &AssetServer,
            ) -> Result<GpuDispatchSpec, ExecutionError> {
                ($prepare)(i, a)
            }
        }
    };
}

gpu_node!(
    ResizeImage,
    image_ports(&[("width", Type::U64), ("height", Type::U64)], false),
    |i: &PortValues, a: &AssetServer| {
        let mut d = GpuDispatchSpec::unary(a.load(RESIZE_SHADER), input_image(i, "input")?);
        d.output_size = Some(UVec2::new(
            u32_input(i, "width")?.max(1),
            u32_input(i, "height")?.max(1),
        ));
        Ok(d)
    }
);
gpu_node!(
    CropImage,
    image_ports(
        &[
            ("x", Type::U64),
            ("y", Type::U64),
            ("width", Type::U64),
            ("height", Type::U64)
        ],
        false
    ),
    |i: &PortValues, a: &AssetServer| {
        let mut d = GpuDispatchSpec::unary(a.load(CROP_SHADER), input_image(i, "input")?);
        d.parameters[0] = u32_input(i, "x")?;
        d.parameters[1] = u32_input(i, "y")?;
        d.output_size = Some(UVec2::new(
            u32_input(i, "width")?.max(1),
            u32_input(i, "height")?.max(1),
        ));
        Ok(d)
    }
);
gpu_node!(
    CompositeImage,
    image_ports(&[("opacity", Type::F32)], true),
    |i: &PortValues, a: &AssetServer| {
        let mut d = GpuDispatchSpec::unary(a.load(COMPOSITE_SHADER), input_image(i, "input")?);
        d.inputs.push(input_image(i, "foreground")?);
        d.parameters[0] = f32_input(i, "opacity")?.to_bits();
        Ok(d)
    }
);
gpu_node!(
    ColorAdjust,
    image_ports(
        &[
            ("exposure", Type::F32),
            ("contrast", Type::F32),
            ("saturation", Type::F32)
        ],
        false
    ),
    |i: &PortValues, a: &AssetServer| {
        let mut d = GpuDispatchSpec::unary(a.load(COLOR_ADJUST_SHADER), input_image(i, "input")?);
        d.parameters[0] = f32_input(i, "exposure")?.to_bits();
        d.parameters[1] = f32_input(i, "contrast")?.to_bits();
        d.parameters[2] = f32_input(i, "saturation")?.to_bits();
        Ok(d)
    }
);
