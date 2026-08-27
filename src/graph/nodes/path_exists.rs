use std::{collections::BTreeMap, path::Path};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::SndData;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        node::{
            CpuExecute, NodeSpec, PortDescriptor, PortDirection, Ports, ReflectCpuExecute,
            ReflectNodeSpec,
        },
        types::{PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct PathExists;

impl NodeSpec for PathExists {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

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
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Bool),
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

impl CpuExecute for PathExists {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let path = as_path("path", input(inputs, "path")?)?;

        let mut outputs = PortValues::new();
        outputs.insert(
            "output".into(),
            RuntimeValue::Cpu(SndData::Bool(path.exists())),
        );
        Ok(outputs)
    }
}
