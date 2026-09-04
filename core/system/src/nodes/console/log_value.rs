use std::collections::BTreeMap;

use bevy::prelude::*;
use snd_exec::{ExecutionError, PortValues, input};
use snd_graph::{
    CpuExecute, NodeSpec, PortDescriptor, PortRole, Ports, ReflectCpuExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Log;

impl NodeSpec for Log {
    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "exec".into(),
            PortDescriptor::input(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
        );
        output.insert("value".into(), PortDescriptor::input(PortType::any()));
        output.insert(
            "then".into(),
            PortDescriptor::output(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
        );
        output
    }
}

impl CpuExecute for Log {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = input(inputs, "value")?;

        println!("{path:?}");

        Ok(PortValues::new())
    }
}
