use std::collections::BTreeMap;

use bevy::{feathers::display::label, prelude::*};
use derive_more::Display;
use smol_str::SmolStr;
use snd_file::SndData;
use strum::{EnumIter, EnumString};

use crate::{
    NodePropertyMarker, enum_select,
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        NodeStyle,
        node::{
            CpuExecute, NodeSpec, PortDescriptor, PortDirection, ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{MathPrimitive, MathType, PrimitiveType, Type},
    },
};

#[derive(Debug, Display, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum MathOperationKind {
    #[default]
    Addition,
    Subtraction,
    Division,
    Multiplication,
}

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MathOperation {
    kind:      MathOperationKind,
    primitive: MathPrimitive,
}

impl NodeSpec for MathOperation {
    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(header(self.kind, self.primitive)),
            ..Default::default()
        }
    }

    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> crate::graph::node::Ports {
        let mut ports = BTreeMap::new();

        ports.insert(
            "a".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    self.primitive,
                ))),
                direction: PortDirection::Input,
            },
        );

        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    self.primitive,
                ))),
                direction: PortDirection::Output,
            },
        );

        ports.insert(
            "b".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    self.primitive,
                ))),
                direction: PortDirection::Input,
            },
        );

        ports
    }
}

fn header(kind: MathOperationKind, primitive: MathPrimitive) -> impl SceneList {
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
