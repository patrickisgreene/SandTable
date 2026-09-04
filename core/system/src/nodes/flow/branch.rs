use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{PlainValue, RuntimeValue};
use snd_graph::{
    ExecutionError, FlowExecute, NodeSpec, PortDescriptor, PortRole, PortValues, Ports,
    ReflectFlowExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, FlowExecute)]
pub struct Branch;

impl NodeSpec for Branch {
    fn category(&self) -> Option<SmolStr> { Some("Flow".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "exec".into(),
                PortDescriptor::input(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "condition".into(),
                PortDescriptor::input(PortType::exact(Type::Bool)),
            ),
            (
                "true".into(),
                PortDescriptor::output(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "false".into(),
                PortDescriptor::output(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
        ]
        .into()
    }
}

impl FlowExecute for Branch {
    fn activate(&self, inputs: &PortValues) -> Result<Vec<SmolStr>, ExecutionError> {
        match inputs.get("condition") {
            Some(RuntimeValue::Cpu(PlainValue::Bool(true))) => Ok(vec!["true".into()]),
            Some(RuntimeValue::Cpu(PlainValue::Bool(false))) => Ok(vec!["false".into()]),
            Some(_) => Err(ExecutionError::TypeMismatch {
                port:     "condition".into(),
                expected: "bool".into(),
                actual:   "other".into(),
            }),
            None => Err(ExecutionError::MissingInput {
                port: "condition".into(),
            }),
        }
    }
}
