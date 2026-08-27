use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::SndData;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, input},
    graph::{
        CpuExecute, ExecutionKind, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
        ReflectCpuExecute, ReflectNodeSpec,
        types::{PrimitiveType, Type},
    },
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ToString;

impl NodeSpec for ToString {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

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
            "input".into(),
            PortDescriptor {
                ty:        Type::Any,
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Output,
            },
        );
        output
    }
}

impl CpuExecute for ToString {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let value = input(inputs, "input")?;

        let data = match value {
            SndData::Uint(a) => format!("{a}"),
            SndData::Int(a) => format!("{a}"),
            SndData::Uuid(uuid) => format!("{uuid}"),
            SndData::Bool(a) => format!("{a}"),
            SndData::String(a) => a.clone(),
            SndData::Path(path_buf) => format!("{}", path_buf.to_string_lossy()),
            SndData::Float(a) => format!("{a}"),
            SndData::Double(a) => format!("{a}"),
            SndData::Int64(a) => format!("{a}"),
            SndData::Blob(_) => format!("<binary data>"),
        };

        let mut values = PortValues::new();
        values.insert("output".into(), RuntimeValue::Cpu(SndData::String(data)));
        Ok(values)
    }
}
