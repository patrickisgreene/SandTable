use std::{collections::BTreeMap, path::Path};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue, input};
use snd_graph::{
    CpuExecute, NodeExecutionMode, NodeSpec, NodeStyle, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ReadText;

impl NodeSpec for ReadText {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

    fn style(&self) -> snd_graph::NodeStyle {
        NodeStyle {
            push_targetable: true,
            ..Default::default()
        }
    }

    // File I/O is slow enough to stall a frame -- run it off the main thread (see
    // `EXECUTION.md` 2.2).
    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "path".into(),
            PortDescriptor::input(PortType::exact(Type::Path)),
        );
        output.insert(
            "content".into(),
            PortDescriptor::output(PortType::exact(Type::String)),
        );
        output
    }
}

fn as_path<'a>(port: &str, data: &'a PlainValue) -> Result<&'a Path, ExecutionError> {
    match data {
        PlainValue::Path(value) => Ok(value.as_path()),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a path"),
        }),
    }
}

impl CpuExecute for ReadText {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;
        let content = std::fs::read_to_string(path).map_err(|err| ExecutionError::NodeFailed {
            message: format!("failed to read {}: {err}", path.display()),
        })?;

        let mut outputs = PortValues::new();
        outputs.insert(
            "content".into(),
            RuntimeValue::Cpu(PlainValue::String(content)),
        );
        Ok(outputs)
    }
}
