use std::str::FromStr;

use bevy::prelude::*;
use derive_more::{Display, Error};
use serde::{Deserialize, Serialize};
use snd_graph::{Category, ConversionResult, GraphType, GraphTypeSystem};
use strum::EnumIter;

pub type PortType = snd_graph::PortType<Type>;
pub const GRAPH_STAGE_ATTRIBUTE: &str = "stage";

/// Shader stage stored in graph metadata under [`GRAPH_STAGE_ATTRIBUTE`].
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Display,
    EnumIter,
    Serialize,
    Deserialize
)]
pub enum Stage {
    #[default]
    #[display("vertex")]
    Vertex,
    #[display("fragment")]
    Fragment,
    #[display("compute")]
    Compute,
}

impl FromStr for Stage {
    type Err = ParseStageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "vertex" => Ok(Self::Vertex),
            "fragment" => Ok(Self::Fragment),
            "compute" => Ok(Self::Compute),
            _ => Err(ParseStageError),
        }
    }
}

#[derive(Debug, PartialEq, Display, Error)]
#[display("invalid Shader stage")]
pub struct ParseStageError;

/// WESL-oriented types exposed by Shader graph ports in v1.
///
/// Texture formats, storage access, and buffer element types are node properties, not link types.
#[derive(
    enumset::EnumSetType,
    Debug,
    Default,
    Reflect,
    Hash,
    PartialOrd,
    Ord,
    Display,
    EnumIter,
    Serialize,
    Deserialize
)]
pub enum Type {
    #[default]
    #[display("bool")]
    Bool,
    #[display("i32")]
    I32,
    #[display("u32")]
    U32,
    #[display("f32")]
    F32,
    #[display("vec2<bool>")]
    Vec2Bool,
    #[display("vec3<bool>")]
    Vec3Bool,
    #[display("vec4<bool>")]
    Vec4Bool,
    #[display("vec2<i32>")]
    Vec2I32,
    #[display("vec3<i32>")]
    Vec3I32,
    #[display("vec4<i32>")]
    Vec4I32,
    #[display("vec2<u32>")]
    Vec2U32,
    #[display("vec3<u32>")]
    Vec3U32,
    #[display("vec4<u32>")]
    Vec4U32,
    #[display("vec2<f32>")]
    Vec2F32,
    #[display("vec3<f32>")]
    Vec3F32,
    #[display("vec4<f32>")]
    Vec4F32,
    #[display("mat2x2<f32>")]
    Mat2x2F32,
    #[display("mat2x3<f32>")]
    Mat2x3F32,
    #[display("mat2x4<f32>")]
    Mat2x4F32,
    #[display("mat3x2<f32>")]
    Mat3x2F32,
    #[display("mat3x3<f32>")]
    Mat3x3F32,
    #[display("mat3x4<f32>")]
    Mat3x4F32,
    #[display("mat4x2<f32>")]
    Mat4x2F32,
    #[display("mat4x3<f32>")]
    Mat4x3F32,
    #[display("mat4x4<f32>")]
    Mat4x4F32,
    #[display("texture_1d")]
    Texture1d,
    #[display("texture_2d")]
    Texture2d,
    #[display("texture_2d_array")]
    Texture2dArray,
    #[display("texture_3d")]
    Texture3d,
    #[display("texture_cube")]
    TextureCube,
    #[display("texture_cube_array")]
    TextureCubeArray,
    #[display("texture_depth_2d")]
    DepthTexture2d,
    #[display("texture_depth_2d_array")]
    DepthTexture2dArray,
    #[display("texture_depth_cube")]
    DepthTextureCube,
    #[display("texture_depth_cube_array")]
    DepthTextureCubeArray,
    #[display("texture_storage_1d")]
    StorageTexture1d,
    #[display("texture_storage_2d")]
    StorageTexture2d,
    #[display("texture_storage_2d_array")]
    StorageTexture2dArray,
    #[display("texture_storage_3d")]
    StorageTexture3d,
    #[display("sampler")]
    Sampler,
    #[display("sampler_comparison")]
    ComparisonSampler,
    #[display("buffer")]
    Buffer,
    /// Internal ordering token for side-effecting shader nodes; never emitted as a WESL value.
    #[display("flow")]
    Flow,
}

#[derive(Debug, PartialEq, Display, Error)]
#[display("invalid Shader type")]
pub struct ParseTypeError;

impl FromStr for Type {
    type Err = ParseTypeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        enumset::EnumSet::<Self>::all()
            .iter()
            .find(|ty| ty.to_string() == value)
            .ok_or(ParseTypeError)
    }
}

impl GraphType for Type {
    type System = ShaderTypeSystem;

    fn category(self) -> Category {
        Category::new(match self {
            Self::Bool | Self::I32 | Self::U32 | Self::F32 => "Value/Scalar",
            Self::Vec2Bool | Self::Vec3Bool | Self::Vec4Bool => "Value/Vector/Bool",
            Self::Vec2I32 | Self::Vec3I32 | Self::Vec4I32 => "Value/Vector/I32",
            Self::Vec2U32 | Self::Vec3U32 | Self::Vec4U32 => "Value/Vector/U32",
            Self::Vec2F32 | Self::Vec3F32 | Self::Vec4F32 => "Value/Vector/F32",
            Self::Mat2x2F32
            | Self::Mat2x3F32
            | Self::Mat2x4F32
            | Self::Mat3x2F32
            | Self::Mat3x3F32
            | Self::Mat3x4F32
            | Self::Mat4x2F32
            | Self::Mat4x3F32
            | Self::Mat4x4F32 => "Value/Matrix",
            Self::Texture1d
            | Self::Texture2d
            | Self::Texture2dArray
            | Self::Texture3d
            | Self::TextureCube
            | Self::TextureCubeArray => "Resource/Texture/Sampled",
            Self::DepthTexture2d
            | Self::DepthTexture2dArray
            | Self::DepthTextureCube
            | Self::DepthTextureCubeArray => "Resource/Texture/Depth",
            Self::StorageTexture1d
            | Self::StorageTexture2d
            | Self::StorageTexture2dArray
            | Self::StorageTexture3d => "Resource/Texture/Storage",
            Self::Sampler | Self::ComparisonSampler => "Resource/Sampler",
            Self::Buffer => "Resource/Buffer",
            Self::Flow => "Control",
        })
    }

    fn color(self) -> Color {
        match self {
            Self::Bool | Self::I32 | Self::U32 | Self::F32 => Color::srgb_u8(0x22, 0xc5, 0x5e),
            Self::Vec2Bool
            | Self::Vec3Bool
            | Self::Vec4Bool
            | Self::Vec2I32
            | Self::Vec3I32
            | Self::Vec4I32
            | Self::Vec2U32
            | Self::Vec3U32
            | Self::Vec4U32
            | Self::Vec2F32
            | Self::Vec3F32
            | Self::Vec4F32 => Color::srgb_u8(0x06, 0xb6, 0xd4),
            Self::Mat2x2F32
            | Self::Mat2x3F32
            | Self::Mat2x4F32
            | Self::Mat3x2F32
            | Self::Mat3x3F32
            | Self::Mat3x4F32
            | Self::Mat4x2F32
            | Self::Mat4x3F32
            | Self::Mat4x4F32 => Color::srgb_u8(0x3b, 0x82, 0xf6),
            Self::Sampler | Self::ComparisonSampler => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            Self::Buffer => Color::srgb_u8(0xec, 0x48, 0x99),
            Self::Flow => Color::WHITE,
            _ => Color::srgb_u8(0x8b, 0x5c, 0xf6),
        }
    }

    fn is_literal(self) -> bool {
        matches!(
            self,
            Self::Bool
                | Self::I32
                | Self::U32
                | Self::F32
                | Self::Vec2Bool
                | Self::Vec3Bool
                | Self::Vec4Bool
                | Self::Vec2I32
                | Self::Vec3I32
                | Self::Vec4I32
                | Self::Vec2U32
                | Self::Vec3U32
                | Self::Vec4U32
                | Self::Vec2F32
                | Self::Vec3F32
                | Self::Vec4F32
        )
    }
}

impl Type {
    fn numeric_shape(self) -> Option<(u8, u8)> {
        use Type::*;
        Some(match self {
            I32 => (1, 0),
            U32 => (1, 1),
            F32 => (1, 2),
            Vec2I32 => (2, 0),
            Vec2U32 => (2, 1),
            Vec2F32 => (2, 2),
            Vec3I32 => (3, 0),
            Vec3U32 => (3, 1),
            Vec3F32 => (3, 2),
            Vec4I32 => (4, 0),
            Vec4U32 => (4, 1),
            Vec4F32 => (4, 2),
            _ => return None,
        })
    }
}

pub struct ShaderTypeSystem;

impl GraphTypeSystem for ShaderTypeSystem {
    type Type = Type;

    const ID: &'static str = "shader";

    fn can_convert(from: Type, to: Type) -> Option<ConversionResult> {
        let (from_width, from_scalar) = from.numeric_shape()?;
        let (to_width, to_scalar) = to.numeric_shape()?;
        (from_width == to_width && from_scalar != to_scalar).then_some(ConversionResult::WithNode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_labels_roundtrip() {
        for ty in enumset::EnumSet::<Type>::all() {
            assert_eq!(ty.to_string().parse(), Ok(ty));
        }
    }

    #[test]
    fn explicit_numeric_conversions_preserve_width() {
        assert_eq!(
            ShaderTypeSystem::can_convert(Type::Vec3I32, Type::Vec3F32),
            Some(ConversionResult::WithNode)
        );
        assert_eq!(
            ShaderTypeSystem::can_convert(Type::Vec3I32, Type::Vec4F32),
            None
        );
        assert_eq!(ShaderTypeSystem::can_convert(Type::Bool, Type::I32), None);
    }
}
