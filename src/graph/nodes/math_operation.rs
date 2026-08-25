use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use sndfile::SndData;
use strum::{EnumIter, EnumString};

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        node::{
            CpuExecute, NodeSpec, PortDescriptor, PortDirection, ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{MathPrimitive, MathType, PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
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
    kind: MathOperationKind,
}

impl NodeSpec for MathOperation {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> crate::graph::node::Ports {
        let mut ports = BTreeMap::new();

        ports.insert(
            "a".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::I32,
                ))),
                direction: PortDirection::Input,
            },
        );

        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::I32,
                ))),
                direction: PortDirection::Output,
            },
        );

        ports.insert(
            "b".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::I32,
                ))),
                direction: PortDirection::Input,
            },
        );

        ports
    }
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
