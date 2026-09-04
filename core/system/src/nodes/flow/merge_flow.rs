use bevy::prelude::*;
use smol_str::SmolStr;
use snd_graph::{
    ExecutionError, FlowExecute, NodeSpec, PortDescriptor, PortRole, PortValues, Ports,
    ReflectFlowExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, FlowExecute)]
pub struct MergeFlow;

impl NodeSpec for MergeFlow {
    fn category(&self) -> Option<SmolStr> { Some("Flow".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "exec_a".into(),
                PortDescriptor::input(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "exec_b".into(),
                PortDescriptor::input(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "then".into(),
                PortDescriptor::output(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
        ]
        .into()
    }
}

impl FlowExecute for MergeFlow {
    fn activate(&self, _inputs: &PortValues) -> Result<Vec<SmolStr>, ExecutionError> {
        Ok(vec!["then".into()])
    }
}
