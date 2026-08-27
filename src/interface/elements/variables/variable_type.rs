use bevy::reflect::Reflect;
use derive_more::Display;
use snd_file::SndData;
use strum::{EnumIter, EnumString};

use crate::graph::types::{MathPrimitive, MathType, PrimitiveType, Type};

/// The flat set of types a variable can hold. Deliberately not `PrimitiveType` directly -- that
/// enum's `Math(..)`/`Asset(..)` variants are non-leaf and don't flatten into a sane dropdown,
/// the same reason `nodes::constant::ConstantKind` exists instead of using `PrimitiveType` there.
/// Excludes `Uuid` (no `type_input` editor), the vector `MathType`s, `Asset`, and
/// `Quat`/`Transform`/`Shape` (no `SndData` representation *and* `type_input` only renders an
/// inert placeholder label for them).
#[derive(Debug, Display, Default, PartialEq, Eq, Clone, Copy, Hash)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum VariableType {
    #[default]
    String,
    Bool,
    Path,
    Json,
    Ron,
    I32,
    U32,
    F32,
    F64,
    I64,
}

impl VariableType {
    /// The editor type -- what `crate::widgets::type_input` wants.
    pub fn as_primitive(&self) -> PrimitiveType {
        use MathPrimitive as M;
        match self {
            Self::String => PrimitiveType::String,
            Self::Bool => PrimitiveType::Bool,
            Self::Path => PrimitiveType::Path,
            Self::Json => PrimitiveType::Json,
            Self::Ron => PrimitiveType::Ron,
            Self::I32 => PrimitiveType::Math(MathType::Primitive(M::I32)),
            Self::U32 => PrimitiveType::Math(MathType::Primitive(M::U32)),
            Self::F32 => PrimitiveType::Math(MathType::Primitive(M::F32)),
            Self::F64 => PrimitiveType::Math(MathType::Primitive(M::F64)),
            Self::I64 => PrimitiveType::Math(MathType::Primitive(M::I64)),
        }
    }

    /// The port type -- what `PortDescriptor::ty` wants.
    pub fn as_type(&self) -> Type { Type::Primitive(self.as_primitive()) }

    /// Zero value, used when a variable is created and whenever its type changes.
    pub fn default_value(&self) -> SndData {
        match self {
            Self::String | Self::Json | Self::Ron => SndData::String(String::new()),
            Self::Bool => SndData::Bool(false),
            Self::Path => SndData::Path(Default::default()),
            Self::I32 => SndData::Int(0),
            Self::U32 => SndData::Uint(0),
            Self::F32 => SndData::Float(0.0),
            Self::F64 => SndData::Double(0.0),
            Self::I64 => SndData::Int64(0),
        }
    }

    /// True if this type's `type_input` editor is a plain text field, so its value has to be
    /// polled off `EditableText` rather than a `ValueChange<T>` event -- `FeathersTextInput`
    /// doesn't emit one in this bevy version (see `src/widgets/node_picker/search.rs`'s doc
    /// comment).
    pub fn is_text_edited(&self) -> bool {
        matches!(self, Self::String | Self::Path | Self::Json | Self::Ron)
    }
}

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn variable_type_roundtrip() {
        for v in VariableType::iter() {
            assert_eq!(v.to_string().parse::<VariableType>().as_ref(), Ok(&v));
        }
    }

    #[test]
    fn variable_type_invalid() {
        assert!("not_a_type".parse::<VariableType>().is_err());
    }
}
