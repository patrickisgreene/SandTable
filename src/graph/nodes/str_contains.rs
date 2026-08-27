use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::SndData;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        CpuExecute, NodeSpec, PortDescriptor, PortDirection, Ports, ReflectCpuExecute,
        ReflectNodeSpec,
        types::{PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct StrContains;

impl NodeSpec for StrContains {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "haystack".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "needle".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Bool),
                direction: PortDirection::Output,
            },
        );
        output
    }
}

fn as_string<'a>(port: &str, data: &'a SndData) -> Result<&'a str, ExecutionError> {
    match data {
        SndData::String(value) => Ok(value.as_str()),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a string"),
        }),
    }
}

impl CpuExecute for StrContains {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let haystack = as_string("haystack", input(inputs, "haystack")?)?;
        let needle = as_string("needle", input(inputs, "needle")?)?;

        let mut outputs = PortValues::new();
        outputs.insert(
            "output".into(),
            RuntimeValue::Cpu(SndData::Bool(haystack.contains(needle))),
        );
        Ok(outputs)
    }
}
