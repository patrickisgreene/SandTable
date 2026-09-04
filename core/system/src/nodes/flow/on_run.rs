use bevy::prelude::*;
use smol_str::SmolStr;
use snd_graph::{
    ExecutionError, FlowExecute, NodeSpec, PortDescriptor, PortRole, PortValues, Ports,
    ReflectFlowExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, FlowExecute)]
pub struct OnRun;

impl NodeSpec for OnRun {
    fn category(&self) -> Option<SmolStr> { Some("Flow".into()) }

    fn ports(&self) -> Ports {
        [(
            "then".into(),
            PortDescriptor::output(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
        )]
        .into()
    }
}

impl FlowExecute for OnRun {
    fn activate(&self, _inputs: &PortValues) -> Result<Vec<SmolStr>, ExecutionError> {
        Ok(vec!["then".into()])
    }
}
