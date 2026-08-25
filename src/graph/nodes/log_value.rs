use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        NodeStyle,
        node::{
            CpuExecute, NodeSpec, PortDescriptor, PortDirection, Ports, ReflectCpuExecute,
            ReflectNodeSpec,
        },
        types::Type,
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct LogValue;

impl NodeSpec for LogValue {
    fn style(&self) -> NodeStyle {
        NodeStyle {
            pull_targetable: true,
            push_targetable: true,
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "input".into(),
            PortDescriptor {
                ty:        Type::Any,
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Any,
                direction: PortDirection::Output,
            },
        );
        output
    }
}

impl CpuExecute for LogValue {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = input(inputs, "input")?;

        println!("{path:?}");

        let mut outputs = PortValues::new();
        outputs.insert("output".into(), RuntimeValue::Cpu(path.clone()));
        Ok(outputs)
    }
}
