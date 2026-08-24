mod asset;
mod conversion;
mod math;
mod primitive;

pub use asset::*;
use bevy::reflect::Reflect;
pub use conversion::*;
use derive_more::Display;
pub use math::*;
pub use primitive::*;
use serde::{Deserialize, Serialize};

#[derive(
    Debug,
    Reflect,
    PartialEq,
    PartialOrd,
    Clone,
    Copy,
    Hash,
    Eq,
    Ord,
    Display,
    Serialize,
    Deserialize
)]
pub enum Type {
    Any,
    #[display("[{_0}]")]
    Array(PrimitiveType),
    #[display("{_0}")]
    Primitive(PrimitiveType),
}

impl Default for Type {
    fn default() -> Type { Type::Primitive(Default::default()) }
}

impl Type {
    pub fn can_convert(&self, other: Self) -> Option<ConversionResult> {
        match self {
            Type::Any => Some(ConversionResult::None),
            Type::Array(primitive) => match other {
                Type::Any => Some(ConversionResult::None),
                Type::Array(primitive2) => primitive.can_convert(primitive2),
                Type::Primitive(_) => None,
            },
            Type::Primitive(primitive) => match other {
                Type::Any => Some(ConversionResult::None),
                Type::Primitive(primitive2) => primitive.can_convert(primitive2),
                Type::Array(_) => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::*;

    macro_rules! roundtrip_tests {
        ($($roundtrip:ident, $invalid:ident: $ty:ty, $bad:expr;)+) => {$(
            #[test]
            fn $roundtrip() {
                for v in <$ty>::iter() {
                    assert_eq!(v.to_string().parse::<$ty>().as_ref(), Ok(&v));
                }
            }

            #[test]
            fn $invalid() {
                assert!($bad.parse::<$ty>().is_err());
            }
        )+};
    }

    roundtrip_tests! {
        primitive_type_roundtrip, primitive_type_invalid: PrimitiveType, "strnig";
        asset_type_roundtrip, asset_type_invalid: AssetType, "imag";
        math_type_roundtrip, math_type_invalid: MathType, "vec2d<u32>";
        math_primitive_roundtrip, math_primitive_invalid: MathPrimitive, "u32";
        shape_type_roundtrip, shape_type_invalid: ShapeType, "line4d";
        shape_dimension_roundtrip, shape_dimension_invalid: ShapeDimension, "1d";
        vec_dimension_roundtrip, vec_dimension_invalid: VecDimension, "5d";
    }
}
