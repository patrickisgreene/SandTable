mod conversion;
mod port_type;

use std::str::FromStr;

use bevy::{
    color::{Color, Luminance},
    prelude::*,
    reflect::Reflect,
};
pub use conversion::*;
use derive_more::{Display, Error};
pub use port_type::*;
use serde::{Deserialize, Serialize};

/// A single, concrete value kind a port can carry -- e.g. `Type::F32`, `Type::Mesh`. Flat by
/// design (no nesting): grouping ("any numeric", "any asset") is expressed separately by
/// [`TypeCategory`], not by the shape of this enum, so adding a type never means deciding which
/// nesting level it belongs at.
///
/// Fieldless so it can back an [`enumset::EnumSet<Type>`] bitset (see [`TypeConstraint::AnyOf`]/
/// [`TypeCategory::members`]) -- `#[derive(EnumSetType)]` supplies `Copy`/`Clone`/`PartialEq`/`Eq`
/// itself, so those must not also be derived manually here.
#[derive(
    enumset::EnumSetType,
    Debug,
    Default,
    Reflect,
    Hash,
    PartialOrd,
    Ord,
    Display,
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
}

#[derive(Debug, PartialEq, Display, Error)]
#[display("invalid type")]
pub struct ParseTypeError;

impl FromStr for Type {
    type Err = ParseTypeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "string" => Self::String,
            "bool" => Self::Bool,
            "path" => Self::Path,
            "json" => Self::Json,
            "ron" => Self::Ron,
            "U32" => Self::U32,
            "I32" => Self::I32,
            "F32" => Self::F32,
            "I64" => Self::I64,
            "F64" => Self::F64,
            "U64" => Self::U64,
            "Quat" => Self::Quat,
            "Transform" => Self::Transform,
            "vec2<F32>" => Self::Vec2F32,
            "vec3<F32>" => Self::Vec3F32,
            "vec4<F32>" => Self::Vec4F32,
            "vec2<I32>" => Self::Vec2I32,
            "vec3<I32>" => Self::Vec3I32,
            "vec4<I32>" => Self::Vec4I32,
            "image" => Self::Image,
            "font" => Self::Font,
            "mesh" => Self::Mesh,
            "shader" => Self::Shader,
            "buffer" => Self::Buffer,
            "atlas" => Self::Atlas,
            _ => return Err(ParseTypeError),
        })
    }
}

impl Type {
    /// A unique identifying color, used for a port's dot/wire color in the ui.
    pub fn color(&self) -> Color {
        match self {
            // tailwind pink-500
            Self::String => Color::srgb_u8(0xec, 0x48, 0x99),
            // tailwind red-500
            Self::Bool => Color::srgb_u8(0xef, 0x44, 0x44),
            // tailwind amber-500
            Self::Path => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            // tailwind lime-500
            Self::Json => Color::srgb_u8(0x84, 0xcc, 0x16),
            // tailwind orange-500
            Self::Ron => Color::srgb_u8(0xf9, 0x73, 0x16),
            // tailwind emerald-500
            Self::U32 => Color::srgb_u8(0x10, 0xb9, 0x81),
            // tailwind emerald-700
            Self::U64 => Color::srgb_u8(0x04, 0x78, 0x57),
            // tailwind teal-500
            Self::I32 => Color::srgb_u8(0x14, 0xb8, 0xa6),
            // tailwind teal-700
            Self::I64 => Color::srgb_u8(0x0f, 0x76, 0x6e),
            // tailwind green-500
            Self::F32 => Color::srgb_u8(0x22, 0xc5, 0x5e),
            // tailwind green-700
            Self::F64 => Color::srgb_u8(0x15, 0x80, 0x3d),
            // tailwind cyan-500
            Self::Quat => Color::srgb_u8(0x06, 0xb6, 0xd4),
            // tailwind cyan-700
            Self::Transform => Color::srgb_u8(0x0e, 0x74, 0x90),
            Self::Vec2F32 => Self::F32.color().darker(0.1),
            Self::Vec3F32 => Self::F32.color().darker(0.2),
            Self::Vec4F32 => Self::F32.color().darker(0.3),
            Self::Vec2I32 => Self::I32.color().darker(0.1),
            Self::Vec3I32 => Self::I32.color().darker(0.2),
            Self::Vec4I32 => Self::I32.color().darker(0.3),
            // tailwind fuchsia-500
            Self::Image => Color::srgb_u8(0xd9, 0x46, 0xef),
            // tailwind purple-500
            Self::Font => Color::srgb_u8(0xa8, 0x55, 0xf7),
            // tailwind violet-500
            Self::Mesh => Color::srgb_u8(0x8b, 0x5c, 0xf6),
            // tailwind indigo-500
            Self::Shader => Color::srgb_u8(0x63, 0x66, 0xf1),
            // tailwind blue-500
            Self::Buffer => Color::srgb_u8(0x3b, 0x82, 0xf6),
            // tailwind sky-500
            Self::Atlas => Color::srgb_u8(0x0e, 0xa5, 0xe9),
        }
    }

    /// Whether a value of this type can be represented as a single literal that a user could type
    /// in directly at an unlinked input port (see `node::PortDefaults`) -- true for every type
    /// with a matching [`snd_file::SndData`] variant and a sensible single-value editor. `false`
    /// for vectors (no `SndData` variant exists for them -- a vector-typed port value has no
    /// representation to flow through `exec::RuntimeValue::Cpu(SndData)` at execution time
    /// regardless of what the UI could show), `Quat`/`Transform`, and asset types (`Image`/`Font`/
    /// `Mesh`/`Shader`/`Buffer`/`Atlas`, which are handles, not literals).
    pub fn is_literal(self) -> bool {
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
        )
    }
}

/// Registers [`ConversionRules`] as a resource, built once at startup.
pub struct TypesPlugin;

impl Plugin for TypesPlugin {
    fn build(&self, app: &mut App) { app.init_resource::<ConversionRules>(); }
}

#[cfg(test)]
mod tests {
    use enumset::EnumSet;

    use super::*;

    #[test]
    fn type_roundtrip() {
        for v in EnumSet::<Type>::all().iter() {
            assert_eq!(v.to_string().parse::<Type>().as_ref(), Ok(&v));
        }
    }

    #[test]
    fn type_invalid() {
        assert!("strnig".parse::<Type>().is_err());
    }
}
