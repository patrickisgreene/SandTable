//! UI-facing primitive control kinds.
use std::{fmt, str::FromStr};

use bevy::prelude::Color;

/// Primitive value-control kinds used by the generic editor UI.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum UiType {
    #[default]
    String,
    Bool,
    Path,
    Json,
    Ron,
    GraphRef,
    U32,
    I32,
    F32,
    I64,
    F64,
    U64,
    Quat,
    Transform,
    Vec2F32,
    Vec3F32,
    Vec4F32,
    Vec2I32,
    Vec3I32,
    Vec4I32,
    Image,
    Font,
    Mesh,
    Shader,
    Buffer,
    Atlas,
}

impl UiType {
    pub fn is_literal(self) -> bool {
        matches!(
            self,
            Self::String
                | Self::Bool
                | Self::Path
                | Self::Json
                | Self::Ron
                | Self::GraphRef
                | Self::U32
                | Self::I32
                | Self::F32
                | Self::I64
                | Self::F64
                | Self::U64
        )
    }

    pub fn color(self) -> Color {
        use UiType::*;
        match self {
            String => Color::srgb_u8(0xec, 0x48, 0x99),
            Bool => Color::srgb_u8(0xef, 0x44, 0x44),
            Path => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            Json => Color::srgb_u8(0x84, 0xcc, 0x16),
            Ron => Color::srgb_u8(0xf9, 0x73, 0x16),
            GraphRef => Color::srgb_u8(0x64, 0x74, 0x8b),
            U32 => Color::srgb_u8(0x10, 0xb9, 0x81),
            U64 => Color::srgb_u8(0x04, 0x78, 0x57),
            I32 => Color::srgb_u8(0x14, 0xb8, 0xa6),
            I64 => Color::srgb_u8(0x0f, 0x76, 0x6e),
            F32 => Color::srgb_u8(0x22, 0xc5, 0x5e),
            F64 => Color::srgb_u8(0x15, 0x80, 0x3d),
            Quat | Transform | Vec2F32 | Vec3F32 | Vec4F32 | Vec2I32 | Vec3I32 | Vec4I32 => {
                Color::srgb_u8(0x06, 0xb6, 0xd4)
            },
            Image | Font | Mesh | Shader | Buffer | Atlas => Color::srgb_u8(0x8b, 0x5c, 0xf6),
        }
    }
}

impl fmt::Display for UiType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl FromStr for UiType {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        use UiType::*;
        Ok(match value {
            "string" | "String" => String,
            "bool" | "Bool" => Bool,
            "path" | "Path" => Path,
            "json" | "Json" => Json,
            "ron" | "Ron" => Ron,
            "GraphRef" => GraphRef,
            "U32" => U32,
            "I32" => I32,
            "F32" => F32,
            "I64" => I64,
            "F64" => F64,
            "U64" => U64,
            "Quat" => Quat,
            "Transform" => Transform,
            "vec2<F32>" | "Vec2F32" => Vec2F32,
            "vec3<F32>" | "Vec3F32" => Vec3F32,
            "vec4<F32>" | "Vec4F32" => Vec4F32,
            "vec2<I32>" | "Vec2I32" => Vec2I32,
            "vec3<I32>" | "Vec3I32" => Vec3I32,
            "vec4<I32>" | "Vec4I32" => Vec4I32,
            "image" | "Image" => Image,
            "font" | "Font" => Font,
            "mesh" | "Mesh" => Mesh,
            "shader" | "Shader" => Shader,
            "buffer" | "Buffer" => Buffer,
            "atlas" | "Atlas" => Atlas,
            _ => return Err(()),
        })
    }
}
