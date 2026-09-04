use std::str::FromStr;

use bevy::{color::Luminance, prelude::*};
use derive_more::{Display, Error};
use serde::{Deserialize, Serialize};
use snd_graph::{Category, ConversionResult, GraphType, GraphTypeSystem};
use strum::EnumIter;

pub type PortType = snd_graph::PortType<Type>;

#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct BytesValue(pub Vec<u8>);

/// A non-negative duration stored as nanoseconds for stable reflection and persistence.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct DurationValue(pub u64);

/// UTC milliseconds since the Unix epoch.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct DateTimeValue(pub i64);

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
    #[display("string")]
    String,
    #[display("bool")]
    Bool,
    #[display("path")]
    Path,
    #[display("json")]
    Json,
    #[display("ron")]
    Ron,
    Bytes,
    Duration,
    DateTime,
    Uuid,
    U32,
    I32,
    F32,
    I64,
    F64,
    U64,
    Quat,
    Transform,
    #[display("vec2<F32>")]
    Vec2F32,
    #[display("vec3<F32>")]
    Vec3F32,
    #[display("vec4<F32>")]
    Vec4F32,
    #[display("vec2<I32>")]
    Vec2I32,
    #[display("vec3<I32>")]
    Vec3I32,
    #[display("vec4<I32>")]
    Vec4I32,
    #[display("image")]
    Image,
    #[display("font")]
    Font,
    #[display("mesh")]
    Mesh,
    #[display("shader")]
    Shader,
    #[display("buffer")]
    Buffer,
    #[display("atlas")]
    Atlas,
    #[display("execution")]
    Execution,
}

#[derive(Debug, PartialEq, Display, Error)]
#[display("invalid type")]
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

pub struct SystemTypeSystem;

impl GraphType for Type {
    type System = SystemTypeSystem;

    fn category(self) -> Category {
        Category::new(match self {
            Self::U32 | Self::I32 | Self::F32 | Self::I64 | Self::F64 | Self::U64 => "Math/Numeric",
            Self::Vec2F32
            | Self::Vec3F32
            | Self::Vec4F32
            | Self::Vec2I32
            | Self::Vec3I32
            | Self::Vec4I32 => "Math/Vector",
            Self::Quat | Self::Transform => "Math/Transform",
            Self::Image | Self::Font | Self::Mesh | Self::Shader | Self::Buffer | Self::Atlas => {
                "Asset"
            },
            Self::Execution => "Flow",
            _ => "Basic",
        })
    }

    fn color(self) -> Color {
        match self {
            Self::String => Color::srgb_u8(0xec, 0x48, 0x99),
            Self::Bool => Color::srgb_u8(0xef, 0x44, 0x44),
            Self::Path => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            Self::Json => Color::srgb_u8(0x84, 0xcc, 0x16),
            Self::Ron => Color::srgb_u8(0xf9, 0x73, 0x16),
            Self::Bytes => Color::srgb_u8(0x94, 0xa3, 0xb8),
            Self::Duration => Color::srgb_u8(0xfb, 0x92, 0x3c),
            Self::DateTime => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            Self::Uuid => Color::srgb_u8(0xa7, 0x8b, 0xfa),
            Self::U32 => Color::srgb_u8(0x10, 0xb9, 0x81),
            Self::U64 => Color::srgb_u8(0x04, 0x78, 0x57),
            Self::I32 => Color::srgb_u8(0x14, 0xb8, 0xa6),
            Self::I64 => Color::srgb_u8(0x0f, 0x76, 0x6e),
            Self::F32 => Color::srgb_u8(0x22, 0xc5, 0x5e),
            Self::F64 => Color::srgb_u8(0x15, 0x80, 0x3d),
            Self::Quat => Color::srgb_u8(0x06, 0xb6, 0xd4),
            Self::Transform => Color::srgb_u8(0x0e, 0x74, 0x90),
            Self::Vec2F32 => Self::F32.color().darker(0.1),
            Self::Vec3F32 => Self::F32.color().darker(0.2),
            Self::Vec4F32 => Self::F32.color().darker(0.3),
            Self::Vec2I32 => Self::I32.color().darker(0.1),
            Self::Vec3I32 => Self::I32.color().darker(0.2),
            Self::Vec4I32 => Self::I32.color().darker(0.3),
            Self::Image => Color::srgb_u8(0xd9, 0x46, 0xef),
            Self::Font => Color::srgb_u8(0xa8, 0x55, 0xf7),
            Self::Mesh => Color::srgb_u8(0x8b, 0x5c, 0xf6),
            Self::Shader => Color::srgb_u8(0x63, 0x66, 0xf1),
            Self::Buffer => Color::srgb_u8(0x3b, 0x82, 0xf6),
            Self::Atlas => Color::srgb_u8(0x0e, 0xa5, 0xe9),
            Self::Execution => Color::srgb_u8(0xff, 0xff, 0xff),
        }
    }

    fn is_literal(self) -> bool {
        matches!(
            self,
            Self::U32
                | Self::I32
                | Self::F32
                | Self::I64
                | Self::F64
                | Self::U64
                | Self::Bool
                | Self::String
                | Self::Path
                | Self::Json
                | Self::Ron
                | Self::Bytes
                | Self::Duration
                | Self::DateTime
                | Self::Uuid
        )
    }
}

impl Type {
    pub fn color(self) -> Color { GraphType::color(self) }

    pub fn is_literal(self) -> bool { GraphType::is_literal(self) }
}

impl GraphTypeSystem for SystemTypeSystem {
    type Type = Type;

    const ID: &'static str = "system";

    fn can_convert(from: Type, to: Type) -> Option<ConversionResult> {
        use ConversionResult::{Cast, Risky, WithNode};
        use Type::*;
        Some(match (from, to) {
            (String, Path | Json | Ron) => WithNode,
            (Path | Json | Ron | Duration | DateTime | Uuid, String) => Cast,
            (F32, F64)
            | (U32, F64 | I32 | I64 | U64)
            | (I32, F64 | F32 | U32 | I64 | U64)
            | (I64, F64 | F32 | I32 | U32 | U64)
            | (F64, F32 | I64 | U64)
            | (U64, F64 | F32 | I32 | U32 | I64) => Cast,
            (F32, I32 | U32 | I64 | U64) | (U32, F32) | (F64, I32 | U32) => Risky,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use enumset::EnumSet;

    use super::*;

    #[test]
    fn type_roundtrip() {
        for ty in EnumSet::<Type>::all() {
            assert_eq!(ty.to_string().parse(), Ok(ty));
        }
    }
}
