use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::value::{bool_value, output, value};
use crate::{PortType, Type};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum BooleanOperationKind {
    #[default]
    And,
    Or,
    Xor,
    Nand,
    Nor,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct BooleanOperation {
    pub operation: BooleanOperationKind,
}

impl NodeSpec for BooleanOperation {
    fn category(&self) -> Option<SmolStr> { Some("Logic".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "a".into(),
                PortDescriptor::input(PortType::exact(Type::Bool)),
            ),
            (
                "b".into(),
                PortDescriptor::input(PortType::exact(Type::Bool)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for BooleanOperation {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let (a, b) = (bool_value(inputs, "a")?, bool_value(inputs, "b")?);
        let value = match self.operation {
            BooleanOperationKind::And => a && b,
            BooleanOperationKind::Or => a || b,
            BooleanOperationKind::Xor => a ^ b,
            BooleanOperationKind::Nand => !(a && b),
            BooleanOperationKind::Nor => !(a || b),
        };
        Ok(output("value", PlainValue::Bool(value)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Not;
impl NodeSpec for Not {
    fn category(&self) -> Option<SmolStr> { Some("Logic".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "value".into(),
                PortDescriptor::input(PortType::exact(Type::Bool)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Not {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "result",
            PlainValue::Bool(!bool_value(inputs, "value")?),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum CompareKind {
    #[default]
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Compare {
    pub operation: CompareKind,
}
impl NodeSpec for Compare {
    fn category(&self) -> Option<SmolStr> { Some("Logic".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "a".into(),
                PortDescriptor::input(PortType::category("Math/Numeric")),
            ),
            (
                "b".into(),
                PortDescriptor::input(PortType::category("Math/Numeric")),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Compare {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let (a, b) = (numeric(value(inputs, "a")?)?, numeric(value(inputs, "b")?)?);
        let result = match self.operation {
            CompareKind::Equal => a == b,
            CompareKind::NotEqual => a != b,
            CompareKind::Less => a < b,
            CompareKind::LessEqual => a <= b,
            CompareKind::Greater => a > b,
            CompareKind::GreaterEqual => a >= b,
        };
        Ok(output("value", PlainValue::Bool(result)))
    }
}

fn numeric(value: &PlainValue) -> Result<f64, ExecutionError> {
    Ok(match value {
        PlainValue::Uint(v) => (*v).into(),
        PlainValue::Int(v) => (*v).into(),
        PlainValue::Float(v) => (*v).into(),
        PlainValue::Double(v) => *v,
        PlainValue::Int64(v) => *v as f64,
        PlainValue::Uint64(v) => *v as f64,
        _ => {
            return Err(ExecutionError::NodeFailed {
                message: "comparison requires numeric values".into(),
            });
        },
    })
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Select;
impl NodeSpec for Select {
    fn category(&self) -> Option<SmolStr> { Some("Logic".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "condition".into(),
                PortDescriptor::input(PortType::exact(Type::Bool)),
            ),
            ("if_true".into(), PortDescriptor::input(PortType::any())),
            ("if_false".into(), PortDescriptor::input(PortType::any())),
            ("value".into(), PortDescriptor::output(PortType::any())),
        ]
        .into()
    }
}
impl CpuExecute for Select {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let selected = if bool_value(inputs, "condition")? {
            "if_true"
        } else {
            "if_false"
        };
        Ok(output("value", value(inputs, selected)?.clone()))
    }
}

pub struct LogicNodesPlugin;
impl Plugin for LogicNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<BooleanOperationKind>()
            .register_type::<BooleanOperation>()
            .register_type::<Not>()
            .register_type::<CompareKind>()
            .register_type::<Compare>()
            .register_type::<Select>();
    }
}
