use bevy::reflect::Reflect;
use derive_more::Display;
use snd_file::SndData;
use snd_graph::types::{PortType, Type};
use strum::{EnumIter, EnumString};

/// The flat set of types a variable can hold. Deliberately its own small enum rather than `Type`
/// directly -- `Type` also has asset/vector/`Quat`/`Transform` variants with no `SndData`
/// representation (and `type_input` only renders an inert placeholder label for them), the same
/// reason `nodes::constant::ConstantKind` exists instead of using `Type` there. Excludes `Uuid`
/// (no `type_input` editor) for the same reason.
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
    pub fn as_leaf(&self) -> Type {
        match self {
            Self::String => Type::String,
            Self::Bool => Type::Bool,
            Self::Path => Type::Path,
            Self::Json => Type::Json,
            Self::Ron => Type::Ron,
            Self::I32 => Type::I32,
            Self::U32 => Type::U32,
            Self::F32 => Type::F32,
            Self::F64 => Type::F64,
            Self::I64 => Type::I64,
        }
    }

    /// The port type -- what `PortDescriptor::ty` wants.
    pub fn as_type(&self) -> PortType { PortType::exact(self.as_leaf()) }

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
