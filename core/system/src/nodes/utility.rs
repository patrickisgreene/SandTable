use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{
    CpuExecute, NodeSpec, NodeStyle, PortDescriptor, PortRole, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use super::value::{bool_value, output, string_value};
use crate::{DateTimeValue, PortType, Type};

fn exec_port(input: bool) -> PortDescriptor {
    let descriptor = if input {
        PortDescriptor::input(PortType::exact(Type::Execution))
    } else {
        PortDescriptor::output(PortType::exact(Type::Execution))
    };
    descriptor.with_role(PortRole::Execution)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Assert;
impl NodeSpec for Assert {
    fn category(&self) -> Option<SmolStr> { Some("Utility".into()) }

    fn ports(&self) -> Ports {
        [
            ("exec".into(), exec_port(true)),
            (
                "condition".into(),
                PortDescriptor::input(PortType::exact(Type::Bool)),
            ),
            (
                "message".into(),
                PortDescriptor::input(PortType::exact(Type::String)),
            ),
            ("then".into(), exec_port(false)),
        ]
        .into()
    }
}
impl CpuExecute for Assert {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        if bool_value(i, "condition")? {
            Ok(PortValues::new())
        } else {
            Err(ExecutionError::NodeFailed {
                message: string_value(i, "message")?.into(),
            })
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CurrentTime;
impl NodeSpec for CurrentTime {
    fn category(&self) -> Option<SmolStr> { Some("Utility".into()) }

    fn ports(&self) -> Ports {
        [(
            "value".into(),
            PortDescriptor::output(PortType::exact(Type::DateTime)),
        )]
        .into()
    }
}
impl CpuExecute for CurrentTime {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| ExecutionError::NodeFailed {
                message: e.to_string(),
            })?
            .as_millis() as i64;
        let raw = snd_file::RawValue {
            type_path: std::any::type_name::<DateTimeValue>().to_string().into(),
            bytes:     ron::ser::to_string(&DateTimeValue(millis))
                .unwrap_or_default()
                .into_bytes(),
        };
        Ok(output("value", PlainValue::Raw(raw)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct NewUuid;
impl NodeSpec for NewUuid {
    fn category(&self) -> Option<SmolStr> { Some("Utility".into()) }

    fn ports(&self) -> Ports {
        [(
            "value".into(),
            PortDescriptor::output(PortType::exact(Type::Uuid)),
        )]
        .into()
    }
}
impl CpuExecute for NewUuid {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output("value", PlainValue::Uuid(uuid::Uuid::new_v4())))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct HashValue;
impl NodeSpec for HashValue {
    fn label(&self) -> SmolStr { "Hash".into() }

    fn category(&self) -> Option<SmolStr> { Some("Utility".into()) }

    fn ports(&self) -> Ports {
        [
            ("value".into(), PortDescriptor::input(PortType::any())),
            (
                "bytes".into(),
                PortDescriptor::output(PortType::exact(Type::Bytes)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for HashValue {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let raw = snd_exec::input(i, "value")?.to_raw_value();
        let mut hash = 0xcbf29ce484222325_u64;
        for byte in raw.type_path.as_bytes().iter().chain(&raw.bytes) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        Ok(output(
            "bytes",
            PlainValue::Bytes(hash.to_be_bytes().to_vec()),
        ))
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec)]
pub struct TextNote {
    pub text: String,
}
impl NodeSpec for TextNote {
    fn category(&self) -> Option<SmolStr> { Some("Utility".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            handle: false,
            resizable: true,
            ..Default::default()
        }
    }
}

pub struct UtilityNodesPlugin;
impl Plugin for UtilityNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<Assert>()
            .register_type::<CurrentTime>()
            .register_type::<NewUuid>()
            .register_type::<HashValue>()
            .register_type::<TextNote>();
    }
}
