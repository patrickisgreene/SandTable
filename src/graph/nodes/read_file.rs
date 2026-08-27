use std::{collections::BTreeMap, path::Path};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::SndData;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        node::{
            CpuExecute, ExecutionKind, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
            ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ReadTextFile;

impl NodeSpec for ReadTextFile {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

    fn style(&self) -> crate::graph::NodeStyle {
        NodeStyle {
            push_targetable: true,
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
                direction: PortDirection::Output,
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

impl CpuExecute for ReadTextFile {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;
        let content = std::fs::read_to_string(path).map_err(|err| ExecutionError::NodeFailed {
            message: format!("failed to read {}: {err}", path.display()),
        })?;

        let mut outputs = PortValues::new();
        outputs.insert(
            "content".into(),
            RuntimeValue::Cpu(SndData::String(content)),
        );
        Ok(outputs)
    }
}
