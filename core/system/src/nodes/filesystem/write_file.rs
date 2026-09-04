use std::{collections::BTreeMap, path::Path};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues, input};
use snd_graph::{
    CpuExecute, NodeExecutionMode, NodeSpec, PortDescriptor, PortRole, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct WriteText;

impl NodeSpec for WriteText {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

    // File I/O is slow enough to stall a frame -- run it off the main thread (see
    // `EXECUTION.md` 2.2).
    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "exec".into(),
            PortDescriptor::input(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
        );
        output.insert(
            "path".into(),
            PortDescriptor::input(PortType::exact(Type::Path)),
        );
        output.insert(
            "content".into(),
            PortDescriptor::input(PortType::exact(Type::String)),
        );
        output.insert(
            "overwrite".into(),
            PortDescriptor::input(PortType::exact(Type::Bool)),
        );
        output.insert(
            "then".into(),
            PortDescriptor::output(PortType::exact(Type::Execution)).with_role(PortRole::Execution),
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

fn as_string<'a>(port: &str, data: &'a PlainValue) -> Result<&'a str, ExecutionError> {
    match data {
        PlainValue::String(value) => Ok(value.as_str()),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a string"),
        }),
    }
}

impl CpuExecute for WriteText {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;
        let content = as_string("content", input(inputs, "content")?)?;

        if path.exists() && !matches!(input(inputs, "overwrite")?, PlainValue::Bool(true)) {
            return Err(ExecutionError::NodeFailed {
                message: format!(
                    "{} already exists and overwrite is disabled",
                    path.display()
                ),
            });
        }

        std::fs::write(path, content).map_err(|err| ExecutionError::NodeFailed {
            message: format!("failed to write {}: {err}", path.display()),
        })?;

        Ok(PortValues::new())
    }
}
