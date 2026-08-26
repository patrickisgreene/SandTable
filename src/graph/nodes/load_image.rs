use std::{collections::BTreeMap, path::Path};

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, Image, ImageSampler, ImageType},
    prelude::*,
};
use smol_str::SmolStr;
use sndfile::SndData;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        node::{
            CpuExecute, ExecutionKind, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
            ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{AssetType, PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct LoadImage;

impl NodeSpec for LoadImage {
    fn category(&self) -> Option<SmolStr> { Some("Image".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            push_targetable: true,
            ..Default::default()
        }
    }

    // Disk I/O + CPU-side image decode is slow enough to stall a frame -- run it off the main
    // thread, same as `ReadTextFile`.
    fn execution_kind(&self) -> ExecutionKind { ExecutionKind::Background }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "path".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Path),
                direction: PortDirection::Input,
            },
        );
        ports.insert(
            "image".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Image)),
                direction: PortDirection::Output,
            },
        );
        ports
    }
}

fn as_path<'a>(port: &str, data: &'a SndData) -> Result<&'a Path, ExecutionError> {
    match data {
        SndData::Path(value) => Ok(value.as_path()),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a path"),
        }),
    }
}

impl CpuExecute for LoadImage {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;

        let bytes = std::fs::read(path).map_err(|err| ExecutionError::NodeFailed {
            message: format!("failed to read {}: {err}", path.display()),
        })?;

        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: format!(
                    "{}: no file extension, can't tell what image format this is",
                    path.display()
                ),
            })?;

        // Same decode path `bevy_asset`'s own `ImageLoader` uses -- pure CPU work, no
        // `Assets<Image>`/`World` access needed, safe to run on `AsyncComputeTaskPool`.
        // `is_srgb: true` matches how an ordinary (non-normal-map/non-data) texture is loaded.
        let image = Image::from_buffer(
            &bytes,
            ImageType::Extension(extension),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .map_err(|err| ExecutionError::NodeFailed {
            message: format!("failed to decode {}: {err}", path.display()),
        })?;

        let mut outputs = PortValues::new();
        outputs.insert("image".into(), RuntimeValue::RawImage(image));
        Ok(outputs)
    }
}
