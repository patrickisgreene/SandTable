use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::value::{array_value, output, string_value, value};
use crate::{PortType, Type};

fn string_ports(inputs: &[&str], array: bool) -> Ports {
    inputs
        .iter()
        .map(|n| {
            (
                (*n).into(),
                PortDescriptor::input(if array && *n == "values" {
                    PortType::exact_array(Type::String)
                } else {
                    PortType::exact(Type::String)
                }),
            )
        })
        .chain(std::iter::once((
            "value".into(),
            PortDescriptor::output(PortType::exact(Type::String)),
        )))
        .collect()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Cast {
    pub from: Type,
    pub to:   Type,
}
impl NodeSpec for Cast {
    fn category(&self) -> Option<SmolStr> { Some("Conversion".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(self.from)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(self.to)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Cast {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let input = value(i, "input")?;
        let number = match input {
            PlainValue::Uint(v) => Some(*v as f64),
            PlainValue::Int(v) => Some(*v as f64),
            PlainValue::Uint64(v) => Some(*v as f64),
            PlainValue::Int64(v) => Some(*v as f64),
            PlainValue::Float(v) => Some(*v as f64),
            PlainValue::Double(v) => Some(*v),
            _ => None,
        };
        let converted = match self.to {
            Type::String => PlainValue::String(format!("{input:?}")),
            Type::Path => PlainValue::Path(string_value(i, "input")?.into()),
            Type::U32 => PlainValue::Uint(number.ok_or_else(|| ExecutionError::NodeFailed {
                message: "Cast requires a numeric input".into(),
            })? as u32),
            Type::I32 => PlainValue::Int(number.ok_or_else(|| ExecutionError::NodeFailed {
                message: "Cast requires a numeric input".into(),
            })? as i32),
            Type::U64 => PlainValue::Uint64(number.ok_or_else(|| ExecutionError::NodeFailed {
                message: "Cast requires a numeric input".into(),
            })? as u64),
            Type::I64 => PlainValue::Int64(number.ok_or_else(|| ExecutionError::NodeFailed {
                message: "Cast requires a numeric input".into(),
            })? as i64),
            Type::F32 => PlainValue::Float(number.ok_or_else(|| ExecutionError::NodeFailed {
                message: "Cast requires a numeric input".into(),
            })? as f32),
            Type::F64 => PlainValue::Double(number.ok_or_else(|| ExecutionError::NodeFailed {
                message: "Cast requires a numeric input".into(),
            })?),
            _ if self.from == self.to => input.clone(),
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: format!("unsupported cast from {} to {}", self.from, self.to),
                });
            },
        };
        Ok(output("value", converted))
    }
}
macro_rules! string_pred {
    ($name:ident,$method:ident) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("String".into()) }

            fn ports(&self) -> Ports {
                [
                    (
                        "text".into(),
                        PortDescriptor::input(PortType::exact(Type::String)),
                    ),
                    (
                        "pattern".into(),
                        PortDescriptor::input(PortType::exact(Type::String)),
                    ),
                    (
                        "value".into(),
                        PortDescriptor::output(PortType::exact(Type::Bool)),
                    ),
                ]
                .into()
            }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
                Ok(output(
                    "value",
                    PlainValue::Bool(string_value(i, "text")?.$method(string_value(i, "pattern")?)),
                ))
            }
        }
    };
}
string_pred!(Contains, contains);
string_pred!(StartsWith, starts_with);
string_pred!(EndsWith, ends_with);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum NumberKind {
    I32,
    U32,
    F32,
    #[default]
    F64,
    I64,
    U64,
}
impl NumberKind {
    fn ty(self) -> Type {
        match self {
            Self::I32 => Type::I32,
            Self::U32 => Type::U32,
            Self::F32 => Type::F32,
            Self::F64 => Type::F64,
            Self::I64 => Type::I64,
            Self::U64 => Type::U64,
        }
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ParseNumber {
    pub kind: NumberKind,
}
impl NodeSpec for ParseNumber {
    fn category(&self) -> Option<SmolStr> { Some("Conversion".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "text".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(self.kind.ty())),
            ),
            (
                "valid".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ParseNumber {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let text = string_value(inputs, "text")?;
        let parsed = match self.kind {
            NumberKind::I32 => text.parse().ok().map(PlainValue::Int),
            NumberKind::U32 => text.parse().ok().map(PlainValue::Uint),
            NumberKind::F32 => text.parse().ok().map(PlainValue::Float),
            NumberKind::F64 => text.parse().ok().map(PlainValue::Double),
            NumberKind::I64 => text.parse().ok().map(PlainValue::Int64),
            NumberKind::U64 => text.parse().ok().map(PlainValue::Uint64),
        };
        let valid = parsed.is_some();
        let value = parsed.unwrap_or_else(|| match self.kind {
            NumberKind::I32 => PlainValue::Int(0),
            NumberKind::U32 => PlainValue::Uint(0),
            NumberKind::F32 => PlainValue::Float(0.0),
            NumberKind::F64 => PlainValue::Double(0.0),
            NumberKind::I64 => PlainValue::Int64(0),
            NumberKind::U64 => PlainValue::Uint64(0),
        });
        Ok([
            ("value".into(), snd_exec::RuntimeValue::Cpu(value)),
            (
                "valid".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Bool(valid)),
            ),
        ]
        .into())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ToString;
impl NodeSpec for ToString {
    fn category(&self) -> Option<SmolStr> { Some("Conversion".into()) }

    fn ports(&self) -> Ports {
        [
            ("input".into(), PortDescriptor::input(PortType::any())),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::String)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ToString {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let v = value(i, "input")?;
        let s = match v {
            PlainValue::String(v) => v.clone(),
            PlainValue::Path(v) => v.display().to_string(),
            PlainValue::Bool(v) => v.to_string(),
            PlainValue::Int(v) => v.to_string(),
            PlainValue::Uint(v) => v.to_string(),
            PlainValue::Int64(v) => v.to_string(),
            PlainValue::Uint64(v) => v.to_string(),
            PlainValue::Float(v) => v.to_string(),
            PlainValue::Double(v) => v.to_string(),
            PlainValue::Uuid(v) => v.to_string(),
            _ => format!("{v:?}"),
        };
        Ok(output("value", PlainValue::String(s)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Concat;
impl NodeSpec for Concat {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports { string_ports(&["values", "separator"], true) }
}
impl CpuExecute for Concat {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let values = array_value(i, "values")?
            .iter()
            .map(|v| match v {
                PlainValue::String(v) => Ok(v.as_str()),
                _ => Err(ExecutionError::NodeFailed {
                    message: "Concat values must be strings".into(),
                }),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(output(
            "value",
            PlainValue::String(values.join(string_value(i, "separator")?)),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Format;
impl NodeSpec for Format {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports { string_ports(&["template", "name", "replacement"], false) }
}
impl CpuExecute for Format {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let token = format!("{{{}}}", string_value(i, "name")?);
        Ok(output(
            "value",
            PlainValue::String(
                string_value(i, "template")?.replace(&token, string_value(i, "replacement")?),
            ),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Replace;
impl NodeSpec for Replace {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports { string_ports(&["text", "pattern", "replacement"], false) }
}
impl CpuExecute for Replace {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "value",
            PlainValue::String(
                string_value(i, "text")?
                    .replace(string_value(i, "pattern")?, string_value(i, "replacement")?),
            ),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Split;
impl NodeSpec for Split {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "text".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            (
                "separator".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            (
                "values".into(),
                PortDescriptor::output(PortType::exact_array(Type::String)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Split {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "values",
            PlainValue::Array(
                string_value(i, "text")?
                    .split(string_value(i, "separator")?)
                    .map(|s| PlainValue::String(s.into()))
                    .collect(),
            ),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum TrimKind {
    Start,
    End,
    #[default]
    Both,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Trim {
    pub operation: TrimKind,
}
impl NodeSpec for Trim {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports { string_ports(&["text"], false) }
}
impl CpuExecute for Trim {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let s = string_value(i, "text")?;
        Ok(output(
            "value",
            PlainValue::String(
                match self.operation {
                    TrimKind::Start => s.trim_start(),
                    TrimKind::End => s.trim_end(),
                    TrimKind::Both => s.trim(),
                }
                .into(),
            ),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum CaseKind {
    Lower,
    Upper,
    Title,
    Snake,
    #[default]
    Kebab,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ChangeCase {
    pub operation: CaseKind,
}
impl NodeSpec for ChangeCase {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports { string_ports(&["text"], false) }
}
impl CpuExecute for ChangeCase {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let s = string_value(i, "text")?;
        let words = s
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let v = match self.operation {
            CaseKind::Lower => s.to_lowercase(),
            CaseKind::Upper => s.to_uppercase(),
            CaseKind::Title => words
                .iter()
                .map(|w| {
                    let mut c = w.chars();
                    c.next()
                        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
                .join(" "),
            CaseKind::Snake => words.join("_").to_lowercase(),
            CaseKind::Kebab => words.join("-").to_lowercase(),
        };
        Ok(output("value", PlainValue::String(v)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct StringLength;
impl NodeSpec for StringLength {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "text".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::U64)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for StringLength {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "value",
            PlainValue::Uint64(string_value(i, "text")?.chars().count() as u64),
        ))
    }
}

pub struct StringNodesPlugin;
impl Plugin for StringNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<Cast>()
            .register_type::<NumberKind>()
            .register_type::<ParseNumber>()
            .register_type::<ToString>()
            .register_type::<Concat>()
            .register_type::<Format>()
            .register_type::<Contains>()
            .register_type::<StartsWith>()
            .register_type::<EndsWith>()
            .register_type::<Replace>()
            .register_type::<Split>()
            .register_type::<TrimKind>()
            .register_type::<Trim>()
            .register_type::<CaseKind>()
            .register_type::<ChangeCase>()
            .register_type::<StringLength>();
    }
}
