use std::{collections::BTreeMap, path::Path};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::SndData;

use crate::{
    exec::{ExecutionError, PortValues, input},
    graph::{
        CpuExecute, ExecutionKind, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
        ReflectCpuExecute, ReflectNodeSpec,
        types::{PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct WriteFile;

impl NodeSpec for WriteFile {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

    fn style(&self) -> crate::graph::NodeStyle {
        NodeStyle {
            pull_targetable: true,
            ..Default::default()
        }
    }

    // File I/O is slow enough to stall a frame -- run it off the main thread (see
    // `EXECUTION.md` 2.2).
    fn execution_kind(&self) -> ExecutionKind { ExecutionKind::Background }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "path".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Path),
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "content".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Input,
            },
        );
        output
    }
}

fn as_path<'a>(port: &str, data: &'a SndData) -> Result<&'a Path, ExecutionError> {
    match data {
        SndData::Path(value) => Ok(value.as_path()),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a path"),
        }),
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

impl CpuExecute for WriteFile {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;
        let content = as_string("content", input(inputs, "content")?)?;

        std::fs::write(path, content).map_err(|err| ExecutionError::NodeFailed {
            message: format!("failed to write {}: {err}", path.display()),
        })?;

        Ok(PortValues::new())
    }
}
