use std::io::Cursor;

use bevy::prelude::*;
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use smol_str::SmolStr;
use snd_exec::{ExecutionError, ImageValue, PlainValue, PortValues, RuntimeValue, input};
use snd_graph::{
    MainThreadExecute, MainThreadExecutionContext, NodeExecutionMode, NodeSpec, PortDescriptor,
    PortRole, Ports, ReflectMainThreadExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

fn image_handle(inputs: &PortValues) -> Result<&Handle<Image>, ExecutionError> {
    match inputs.get("image") {
        Some(RuntimeValue::Image(ImageValue(handle))) => Ok(handle),
        _ => Err(ExecutionError::NodeFailed {
            message: "'image' is not a resolved image asset".into(),
        }),
    }
}
fn image_data(
    inputs: &PortValues,
    context: &MainThreadExecutionContext,
) -> Result<(u32, u32, Vec<u8>), ExecutionError> {
    let image =
        context
            .images
            .get(image_handle(inputs)?)
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: "image asset is not loaded".into(),
            })?;
    let size = image.texture_descriptor.size;
    let data = image
        .data
        .clone()
        .ok_or_else(|| ExecutionError::NodeFailed {
            message: "image has no CPU-readable pixels; GPU readback is required".into(),
        })?;
    Ok((size.width, size.height, data))
}
fn encode(
    inputs: &PortValues,
    context: &MainThreadExecutionContext,
) -> Result<Vec<u8>, ExecutionError> {
    let (w, h, data) = image_data(inputs, context)?;
    let rgba = ImageBuffer::<Rgba<u8>, _>::from_raw(w, h, data).ok_or_else(|| {
        ExecutionError::NodeFailed {
            message: "image is not packed RGBA8 data".into(),
        }
    })?;
    let format = match input(inputs, "format")? {
        PlainValue::String(v)
            if v.eq_ignore_ascii_case("jpeg") || v.eq_ignore_ascii_case("jpg") =>
        {
            ImageFormat::Jpeg
        },
        _ => ImageFormat::Png,
    };
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba)
        .write_to(&mut bytes, format)
        .map_err(|e| ExecutionError::NodeFailed {
            message: format!("failed to encode image: {e}"),
        })?;
    Ok(bytes.into_inner())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, MainThreadExecute)]
pub struct ImageInfo;
impl NodeSpec for ImageInfo {
    fn category(&self) -> Option<SmolStr> { Some("Image".into()) }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }

    fn ports(&self) -> Ports {
        [
            (
                "image".into(),
                PortDescriptor::input(PortType::exact(Type::Image)),
            ),
            (
                "width".into(),
                PortDescriptor::output(PortType::exact(Type::U64)),
            ),
            (
                "height".into(),
                PortDescriptor::output(PortType::exact(Type::U64)),
            ),
            (
                "format".into(),
                PortDescriptor::output(PortType::exact(Type::String)),
            ),
        ]
        .into()
    }
}
impl MainThreadExecute for ImageInfo {
    fn execute(
        &self,
        i: &PortValues,
        c: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        let image = c
            .images
            .get(image_handle(i)?)
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: "image asset is not loaded".into(),
            })?;
        let size = image.texture_descriptor.size;
        Ok([
            (
                "width".into(),
                RuntimeValue::Cpu(PlainValue::Uint64(size.width as u64)),
            ),
            (
                "height".into(),
                RuntimeValue::Cpu(PlainValue::Uint64(size.height as u64)),
            ),
            (
                "format".into(),
                RuntimeValue::Cpu(PlainValue::String(format!(
                    "{:?}",
                    image.texture_descriptor.format
                ))),
            ),
        ]
        .into())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, MainThreadExecute)]
pub struct EncodeImage;
impl NodeSpec for EncodeImage {
    fn category(&self) -> Option<SmolStr> { Some("Image/Output".into()) }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }

    fn ports(&self) -> Ports {
        [
            (
                "image".into(),
                PortDescriptor::input(PortType::exact(Type::Image)),
            ),
            (
                "format".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            (
                "bytes".into(),
                PortDescriptor::output(PortType::exact(Type::Bytes)),
            ),
        ]
        .into()
    }
}
impl MainThreadExecute for EncodeImage {
    fn execute(
        &self,
        i: &PortValues,
        c: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        Ok([(
            "bytes".into(),
            RuntimeValue::Cpu(PlainValue::Bytes(encode(i, c)?)),
        )]
        .into())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, MainThreadExecute)]
pub struct SaveImage;
impl NodeSpec for SaveImage {
    fn category(&self) -> Option<SmolStr> { Some("Image/Output".into()) }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }

    fn ports(&self) -> Ports {
        [
            (
                "exec".into(),
                PortDescriptor::input(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "image".into(),
                PortDescriptor::input(PortType::exact(Type::Image)),
            ),
            (
                "path".into(),
                PortDescriptor::input(PortType::exact(Type::Path)),
            ),
            (
                "format".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            (
                "then".into(),
                PortDescriptor::output(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "written".into(),
                PortDescriptor::output(PortType::exact(Type::U64)),
            ),
        ]
        .into()
    }
}
impl MainThreadExecute for SaveImage {
    fn execute(
        &self,
        i: &PortValues,
        c: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        let bytes = encode(i, c)?;
        let path = match input(i, "path")? {
            PlainValue::Path(v) => v,
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: "'path' is not a path".into(),
                });
            },
        };
        std::fs::write(path, &bytes).map_err(|e| ExecutionError::NodeFailed {
            message: format!("failed to save {}: {e}", path.display()),
        })?;
        Ok([(
            "written".into(),
            RuntimeValue::Cpu(PlainValue::Uint64(bytes.len() as u64)),
        )]
        .into())
    }
}
