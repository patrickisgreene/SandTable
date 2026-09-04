use std::str::FromStr;

use bevy::prelude::*;
use derive_more::{Display, Error};
use serde::{Deserialize, Serialize};
use snd_graph::{Category, ConversionResult, GraphType, GraphTypeSystem};
use strum::EnumIter;

pub type PortType = snd_graph::PortType<Type>;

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
    #[display("string")]
    String,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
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
    #[display("vec2<i64>")]
    Vec2I64,
    #[display("vec3<i64>")]
    Vec3I64,
    #[display("vec4<i64>")]
    Vec4I64,
    #[display("vec2<u64>")]
    Vec2U64,
    #[display("vec3<u64>")]
    Vec3U64,
    #[display("vec4<u64>")]
    Vec4U64,
    #[display("vec2<f32>")]
    Vec2F32,
    #[display("vec3<f32>")]
    Vec3F32,
    #[display("vec4<f32>")]
    Vec4F32,
    #[display("vec2<f64>")]
    Vec2F64,
    #[display("vec3<f64>")]
    Vec3F64,
    #[display("vec4<f64>")]
    Vec4F64,
    #[display("mat3x3<f32>")]
    Mat3F32,
    #[display("mat4x4<f32>")]
    Mat4F32,
    Transform,
    GraphRef,
    Points,
    Curve,
    Volume,
    Mesh,
}

#[derive(Debug, PartialEq, Display, Error)]
#[display("invalid Geometry type")]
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
    type System = GeometryTypeSystem;

    fn category(self) -> Category {
        Category::new(match self {
            Self::Bool => "Basic/Bool",
            Self::String => "Basic/String",
            Self::I32 | Self::U32 | Self::I64 | Self::U64 | Self::F32 | Self::F64 => "Basic/Scalar",
            Self::Vec2I32 | Self::Vec3I32 | Self::Vec4I32 => "Basic/Vector/I32",
            Self::Vec2U32 | Self::Vec3U32 | Self::Vec4U32 => "Basic/Vector/U32",
            Self::Vec2I64 | Self::Vec3I64 | Self::Vec4I64 => "Basic/Vector/I64",
            Self::Vec2U64 | Self::Vec3U64 | Self::Vec4U64 => "Basic/Vector/U64",
            Self::Vec2F32 | Self::Vec3F32 | Self::Vec4F32 => "Basic/Vector/F32",
            Self::Vec2F64 | Self::Vec3F64 | Self::Vec4F64 => "Basic/Vector/F64",
            Self::Mat3F32 | Self::Mat4F32 => "Basic/Matrix",
            Self::Transform => "Basic/Transform",
            Self::GraphRef => "Basic/Reference",
            Self::Points => "Geometry/Points",
            Self::Curve => "Geometry/Curve",
            Self::Volume => "Geometry/Volume",
            Self::Mesh => "Geometry/Mesh",
        })
    }

    fn color(self) -> Color {
        match self {
            Self::Bool => Color::srgb_u8(0xef, 0x44, 0x44),
            Self::String => Color::srgb_u8(0xec, 0x48, 0x99),
            Self::I32 | Self::U32 | Self::I64 | Self::U64 | Self::F32 | Self::F64 => {
                Color::srgb_u8(0x22, 0xc5, 0x5e)
            },
            Self::Vec2I32
            | Self::Vec3I32
            | Self::Vec4I32
            | Self::Vec2U32
            | Self::Vec3U32
            | Self::Vec4U32
            | Self::Vec2I64
            | Self::Vec3I64
            | Self::Vec4I64
            | Self::Vec2U64
            | Self::Vec3U64
            | Self::Vec4U64
            | Self::Vec2F32
            | Self::Vec3F32
            | Self::Vec4F32
            | Self::Vec2F64
            | Self::Vec3F64
            | Self::Vec4F64 => Color::srgb_u8(0x06, 0xb6, 0xd4),
            Self::Mat3F32 | Self::Mat4F32 | Self::Transform => Color::srgb_u8(0x3b, 0x82, 0xf6),
            Self::GraphRef => Color::srgb_u8(0x64, 0x74, 0x8b),
            Self::Points => Color::srgb_u8(0x84, 0xcc, 0x16),
            Self::Curve => Color::srgb_u8(0x14, 0xb8, 0xa6),
            Self::Volume => Color::srgb_u8(0xa8, 0x55, 0xf7),
            Self::Mesh => Color::srgb_u8(0x8b, 0x5c, 0xf6),
        }
    }

    fn is_literal(self) -> bool {
        matches!(
            self,
            Self::Bool
                | Self::String
                | Self::I32
                | Self::U32
                | Self::I64
                | Self::U64
                | Self::F32
                | Self::F64
                | Self::GraphRef
        )
    }
}

impl Type {
    fn numeric_shape(self) -> Option<(u8, u8)> {
        use Type::*;
        Some(match self {
            I32 => (1, 0),
            U32 => (1, 1),
            I64 => (1, 2),
            U64 => (1, 3),
            F32 => (1, 4),
            F64 => (1, 5),
            Vec2I32 => (2, 0),
            Vec2U32 => (2, 1),
            Vec2I64 => (2, 2),
            Vec2U64 => (2, 3),
            Vec2F32 => (2, 4),
            Vec2F64 => (2, 5),
            Vec3I32 => (3, 0),
            Vec3U32 => (3, 1),
            Vec3I64 => (3, 2),
            Vec3U64 => (3, 3),
            Vec3F32 => (3, 4),
            Vec3F64 => (3, 5),
            Vec4I32 => (4, 0),
            Vec4U32 => (4, 1),
            Vec4I64 => (4, 2),
            Vec4U64 => (4, 3),
            Vec4F32 => (4, 4),
            Vec4F64 => (4, 5),
            _ => return None,
        })
    }
}

pub struct GeometryTypeSystem;

impl GraphTypeSystem for GeometryTypeSystem {
    type Type = Type;

    const ID: &'static str = "geometry";

    fn can_convert(from: Type, to: Type) -> Option<ConversionResult> {
        if let (Some((from_width, from_kind)), Some((to_width, to_kind))) =
            (from.numeric_shape(), to.numeric_shape())
            && from_width == to_width
            && from_kind != to_kind
        {
            return Some(ConversionResult::WithNode);
        }
        matches!(
            (from, to),
            (Type::Points, Type::Mesh)
                | (Type::Curve, Type::Mesh)
                | (Type::Mesh, Type::Volume)
                | (Type::Volume, Type::Mesh)
        )
        .then_some(ConversionResult::WithNode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_roundtrip() {
        for ty in enumset::EnumSet::<Type>::all() {
            assert_eq!(ty.to_string().parse(), Ok(ty));
        }
    }

    #[test]
    fn conversions_are_explicit_and_preserve_numeric_shape() {
        assert_eq!(
            GeometryTypeSystem::can_convert(Type::Vec3I64, Type::Vec3F32),
            Some(ConversionResult::WithNode)
        );
        assert_eq!(
            GeometryTypeSystem::can_convert(Type::Vec3I64, Type::Vec4F32),
            None
        );
        assert_eq!(
            GeometryTypeSystem::can_convert(Type::Mesh, Type::Volume),
            Some(ConversionResult::WithNode)
        );
        assert_eq!(
            GeometryTypeSystem::can_convert(Type::Points, Type::Curve),
            None
        );
    }

    #[test]
    fn only_types_with_compact_controls_are_literals() {
        assert!(Type::Bool.is_literal());
        assert!(Type::F64.is_literal());
        assert!(!Type::Vec3F32.is_literal());
        assert!(!Type::Transform.is_literal());
        assert!(!Type::Mesh.is_literal());
        assert!(Type::GraphRef.is_literal());
    }
}
