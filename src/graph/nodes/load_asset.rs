use std::{collections::BTreeMap, path::Path};

use bevy::{
    asset::RenderAssetUsages,
    feathers::display::label,
    image::{CompressedImageFormats, Image, ImageSampler, ImageType},
    prelude::*,
    shader::Shader,
};
use derive_more::Display;
use smol_str::SmolStr;
use snd_file::SndData;
use strum::{EnumIter, EnumString};

use crate::{
    elements::NodePropertyMarker,
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        node::{
            CpuExecute, ExecutionKind, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
            ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{AssetType, PrimitiveType, Type},
    },
    widgets::enum_select,
};

/// The node's own asset-kind picker -- deliberately *not* `AssetType` itself, same reasoning as
/// `nodes::shape_constant::ShapeFamily` vs `ShapeType`: `AssetType`'s `#[display]` text is
/// lowercase (`"image"`), but `enum_select`'s chosen-variant round trip
/// (`widgets::node::properties::respawn_string_body`) applies the picked string as a
/// [`DynamicEnum`](bevy::reflect::enums::DynamicEnum) *unit variant named after it*, which only
/// works if the string is the exact Rust variant identifier. Also deliberately scoped down to just
/// the kinds [`LoadAsset::execute`] actually knows how to load -- `AssetType` has other variants
/// (`Font`/`Mesh`/`Buffer`/`Atlas`) with no loader behind them yet.
#[derive(Debug, Display, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum LoadAssetKind {
    #[default]
    Image,
    Shader,
}

impl LoadAssetKind {
    fn as_asset_type(self) -> AssetType {
        match self {
            Self::Image => AssetType::Image,
            Self::Shader => AssetType::Shader,
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct LoadAsset {
    kind: LoadAssetKind,
}

impl NodeSpec for LoadAsset {
    fn category(&self) -> Option<SmolStr> { Some("Image".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            push_targetable: true,
            header: Box::new(header(self.kind)),
            ..Default::default()
        }
    }

    // Disk I/O + CPU-side decode is slow enough to stall a frame -- run it off the main thread,
    // same as `ReadTextFile`.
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
            "asset".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(self.kind.as_asset_type())),
                direction: PortDirection::Output,
            },
        );
        ports
    }
}

fn header(kind: LoadAssetKind) -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(6),
            }
            Children [
                label("asset"),
                (
                    enum_select(kind)
                    NodePropertyMarker({SmolStr::new_static("kind")})
                )
            ]
        )
    ]
}

fn as_path<'a>(port: &str, data: &'a SndData) -> Result<&'a Path, ExecutionError> {
    match data {
        SndData::Path(value) => Ok(value.as_path()),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a path"),
        }),
    }
}

impl CpuExecute for LoadAsset {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;

        let mut outputs = PortValues::new();
        match self.kind {
            LoadAssetKind::Image => {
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
                // `is_srgb: true` matches how an ordinary (non-normal-map/non-data) texture is
                // loaded.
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

                outputs.insert("asset".into(), RuntimeValue::RawImage(image));
            },
            LoadAssetKind::Shader => {
                let source =
                    std::fs::read_to_string(path).map_err(|err| ExecutionError::NodeFailed {
                        message: format!("failed to read {}: {err}", path.display()),
                    })?;

                let shader = Shader::from_wgsl(source, path.display().to_string());
                outputs.insert("asset".into(), RuntimeValue::RawShader(shader));
            },
        }

        Ok(outputs)
    }
}
