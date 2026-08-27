use bevy::color::Color;
use enumset::{EnumSet, enum_set};

use crate::types::Type;

/// A port's declared type constraint plus whether it expects an array of that constraint rather
/// than a single value -- kept orthogonal to [`TypeConstraint`] so array-ness doesn't have to be
/// baked into every individual type variant (mirrors the old `Type::Array(PrimitiveType)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortType {
    pub constraint: TypeConstraint,
    pub array:      bool,
}

/// What a port will accept: a single exact type, an ad-hoc set of types, a named reusable group
/// of types ([`TypeCategory`]), or anything at all ([`Any`](TypeConstraint::Any) -- an intentional
/// escape hatch, e.g. `nodes::log_value::LogValue`'s ports, not a type-safety workaround).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeConstraint {
    Any,
    Exact(Type),
    AnyOf(EnumSet<Type>),
    Category(TypeCategory),
}

/// A named, reusable group of [`Type`]s a port can accept -- e.g. "any numeric type" for a math
/// node's input, or "any asset type" for a generic asset-consuming port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeCategory {
    Numeric,
    Vector,
    /// `Numeric` union `Vector` union `{Quat, Transform}`.
    Math,
    Asset,
}

impl TypeCategory {
    pub fn members(self) -> EnumSet<Type> {
        match self {
            Self::Numeric => {
                enum_set!(Type::U32 | Type::I32 | Type::F32 | Type::I64 | Type::F64 | Type::U64)
            },
            Self::Vector => enum_set!(
                Type::Vec2F32
                    | Type::Vec3F32
                    | Type::Vec4F32
                    | Type::Vec2I32
                    | Type::Vec3I32
                    | Type::Vec4I32
            ),
            Self::Math => {
                Self::Numeric.members()
                    | Self::Vector.members()
                    | enum_set!(Type::Quat | Type::Transform)
            },
            Self::Asset => enum_set!(
                Type::Image | Type::Font | Type::Mesh | Type::Shader | Type::Buffer | Type::Atlas
            ),
        }
    }

    /// A fixed swatch for this category -- used by `node::port::port_color` when a port's
    /// constraint is a `Category` rather than a single exact type.
    pub fn color(self) -> Color {
        match self {
            // tailwind slate-500
            Self::Numeric => Color::srgb_u8(0x64, 0x74, 0x8b),
            // tailwind zinc-500
            Self::Vector => Color::srgb_u8(0x71, 0x71, 0x7a),
            // tailwind stone-500
            Self::Math => Color::srgb_u8(0x78, 0x71, 0x6c),
            // tailwind neutral-500
            Self::Asset => Color::srgb_u8(0x73, 0x73, 0x73),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Numeric => "numeric",
            Self::Vector => "vector",
            Self::Math => "math",
            Self::Asset => "asset",
        }
    }
}

impl PortType {
    pub fn any() -> Self {
        Self {
            constraint: TypeConstraint::Any,
            array:      false,
        }
    }

    pub fn exact(ty: Type) -> Self {
        Self {
            constraint: TypeConstraint::Exact(ty),
            array:      false,
        }
    }

    pub fn exact_array(ty: Type) -> Self {
        Self {
            constraint: TypeConstraint::Exact(ty),
            array:      true,
        }
    }

    pub fn any_of(set: EnumSet<Type>) -> Self {
        Self {
            constraint: TypeConstraint::AnyOf(set),
            array:      false,
        }
    }

    pub fn category(category: TypeCategory) -> Self {
        Self {
            constraint: TypeConstraint::Category(category),
            array:      false,
        }
    }

    /// Every concrete [`Type`] this port constraint would accept, expanded to a flat set --
    /// used by [`ConversionRules::negotiate`](super::ConversionRules::negotiate) to compare two
    /// ports regardless of which `TypeConstraint` variant either side uses.
    pub fn candidates(&self) -> EnumSet<Type> {
        match self.constraint {
            TypeConstraint::Any => EnumSet::all(),
            TypeConstraint::Exact(ty) => EnumSet::only(ty),
            TypeConstraint::AnyOf(set) => set,
            TypeConstraint::Category(category) => category.members(),
        }
    }
}

impl Default for PortType {
    fn default() -> Self { Self::exact(Type::default()) }
}
