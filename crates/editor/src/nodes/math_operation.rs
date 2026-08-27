use std::collections::BTreeMap;

use bevy::{feathers::display::label, prelude::*};
use derive_more::Display;
use smol_str::SmolStr;
use snd_file::SndData;
use snd_graph::{
    CpuExecute, NodeSpec, NodeStyle, PortDescriptor, PortDirection, ReflectCpuExecute,
    ReflectNodeSpec,
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    types::{PortType, Type},
};
use strum::{EnumIter, EnumString};

use crate::{NodePropertyMarker, enum_select};

#[derive(Debug, Display, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum MathOperationKind {
    #[default]
    Addition,
    Subtraction,
    Division,
    Multiplication,
}

/// The set of numeric [`Type`]s a `MathOperation` port can carry. Deliberately its own small,
/// node-local enum rather than reusing `Type` directly -- `Quat`/`Transform` (which used to sit
/// alongside the numeric variants in the old `MathPrimitive`) don't support arithmetic, so they're
/// excluded here rather than carried along as an oversight.
#[derive(Debug, Display, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum MathOperationPrimitive {
    #[default]
    I32,
    U32,
    F32,
    F64,
    I64,
    U64,
}

impl MathOperationPrimitive {
    fn as_type(self) -> Type {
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

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MathOperation {
    kind:      MathOperationKind,
    primitive: MathOperationPrimitive,
}

impl NodeSpec for MathOperation {
    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(header(self.kind, self.primitive)),
            ..Default::default()
        }
    }

    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> snd_graph::Ports {
        let mut ports = BTreeMap::new();

        ports.insert(
            "a".into(),
            PortDescriptor {
                ty:        PortType::exact(self.primitive.as_type()),
                direction: PortDirection::Input,
            },
        );

        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        PortType::exact(self.primitive.as_type()),
                direction: PortDirection::Output,
            },
        );

        ports.insert(
            "b".into(),
            PortDescriptor {
                ty:        PortType::exact(self.primitive.as_type()),
                direction: PortDirection::Input,
            },
        );

        ports
    }
}

fn header(kind: MathOperationKind, primitive: MathOperationPrimitive) -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_content: AlignContent::SpaceBetween
            }
            Children [
                label("operation"),
                (
                    enum_select(kind)
                    NodePropertyMarker({smol_str::SmolStr::new_static("kind")})
                )
            ]
        ),
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_content: AlignContent::SpaceBetween
            }
            Children [
                label("primitive"),
                (
                    enum_select(primitive)
                    NodePropertyMarker({smol_str::SmolStr::new_static("primitive")})
                )
            ]
        )
    ]
}

fn as_i32(port: &str, data: &SndData) -> Result<i32, ExecutionError> {
    match data {
        SndData::Int(value) => Ok(*value),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not an i32"),
        }),
    }
}

impl CpuExecute for MathOperation {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = as_i32("a", input(inputs, "a")?)?;
        let b = as_i32("b", input(inputs, "b")?)?;

        let result = match self.kind {
            MathOperationKind::Addition => a.wrapping_add(b),
            MathOperationKind::Subtraction => a.wrapping_sub(b),
            MathOperationKind::Multiplication => a.wrapping_mul(b),
            MathOperationKind::Division => {
                if b == 0 {
                    return Err(ExecutionError::NodeFailed {
                        message: "division by zero".into(),
                    });
                }
                a / b
            },
        };

        let mut outputs = PortValues::new();
        outputs.insert("output".into(), RuntimeValue::Cpu(SndData::Int(result)));
        Ok(outputs)
    }
}
