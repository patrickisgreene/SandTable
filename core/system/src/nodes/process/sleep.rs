use std::{collections::BTreeMap, time::Duration};

use bevy::prelude::*;
use snd_exec::{ExecutionError, PlainValue, PortValues, input};
use snd_graph::{
    CpuExecute, NodeExecutionMode, NodeSpec, PortDescriptor, PortRole, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Delay;

impl NodeSpec for Delay {
    // Blocks its own thread for the sleep duration -- run it off the main thread (see
    // `EXECUTION.md` 2.2), same as `read_file`/`write_file`, so it doesn't stall a frame.
    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "exec".into(),
            PortDescriptor::input(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
        );
        output.insert(
            "duration".into(),
            PortDescriptor::input(PortType::exact(Type::Duration)),
        );
        output.insert(
            "then".into(),
            PortDescriptor::output(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
        );
        output
    }
}

fn as_duration(port: &str, data: &PlainValue) -> Result<Duration, ExecutionError> {
    match data {
        PlainValue::Raw(value) => ron::de::from_bytes::<crate::DurationValue>(&value.bytes)
            .map(|value| Duration::from_nanos(value.0))
            .map_err(|error| ExecutionError::NodeFailed {
                message: format!("'{port}' is not a duration: {error}"),
            }),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a duration"),
        }),
    }
}

impl CpuExecute for Delay {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        std::thread::sleep(as_duration("duration", input(inputs, "duration")?)?);
        Ok(PortValues::new())
    }
}
