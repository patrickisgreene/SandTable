use std::{collections::BTreeMap, time::Duration};

use bevy::prelude::*;
use sndfile::SndData;

use crate::{
    execution::{ExecutionError, PortValues, RuntimeValue, input},
    node::{
        CpuExecute, ExecutionKind, NodeSpec, PortDescriptor, PortDirection, Ports,
        ReflectCpuExecute, ReflectNodeSpec,
    },
    types::{MathPrimitive, MathType, PrimitiveType, Type},
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Sleep;

impl NodeSpec for Sleep {
    // Blocks its own thread for the sleep duration -- run it off the main thread (see
    // `EXECUTION.md` 2.2), same as `read_file`/`write_file`, so it doesn't stall a frame.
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
            "seconds".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::U32,
                ))),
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

fn as_i32<'a>(port: &str, data: &'a SndData) -> Result<i32, ExecutionError> {
    match data {
        SndData::Int(value) => Ok(*value),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a interger"),
        }),
    }
}

impl CpuExecute for Sleep {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let seconds = as_i32("seconds", input(inputs, "seconds")?)?;
        let input = input(inputs, "input")?;

        std::thread::sleep(Duration::from_secs(seconds as u64));

        let mut outputs = PortValues::new();
        outputs.insert("output".into(), RuntimeValue::Cpu(input.clone()));
        Ok(outputs)
    }
}
