use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::value::{output, string_value};
use crate::{PortType, Type};

fn conversion_ports(input: Type, output: Type) -> Ports {
    [
        (
            "value".into(),
            PortDescriptor::input(PortType::exact(input)),
        ),
        (
            "result".into(),
            PortDescriptor::output(PortType::exact(output)),
        ),
    ]
    .into()
}
macro_rules! conversion {
    ($name:ident,$input:expr,$output:expr,$body:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("Structured Data".into()) }

            fn ports(&self) -> Ports { conversion_ports($input, $output) }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
                Ok(output(
                    "result",
                    PlainValue::String(($body)(string_value(i, "value")?)?),
                ))
            }
        }
    };
}
conversion!(ParseJson, Type::String, Type::Json, |s: &str| {
    serde_json::from_str::<serde_json::Value>(s)
        .map(|v| v.to_string())
        .map_err(|e| ExecutionError::NodeFailed {
            message: format!("invalid JSON: {e}"),
        })
});
conversion!(SerializeJson, Type::Json, Type::String, |s: &str| {
    serde_json::from_str::<serde_json::Value>(s)
        .and_then(|v| serde_json::to_string_pretty(&v))
        .map_err(|e| ExecutionError::NodeFailed {
            message: format!("invalid JSON: {e}"),
        })
});
conversion!(ParseRon, Type::String, Type::Ron, |s: &str| {
    let value = ron::from_str::<ron::Value>(s).map_err(|error| ExecutionError::NodeFailed {
        message: format!("invalid RON: {error}"),
    })?;
    ron::ser::to_string(&value).map_err(|error| ExecutionError::NodeFailed {
        message: format!("could not serialize RON: {error}"),
    })
});
conversion!(SerializeRon, Type::Ron, Type::String, |s: &str| {
    let value = ron::from_str::<ron::Value>(s).map_err(|error| ExecutionError::NodeFailed {
        message: format!("invalid RON: {error}"),
    })?;
    ron::ser::to_string_pretty(&value, ron::ser::PrettyConfig::default()).map_err(|error| {
        ExecutionError::NodeFailed {
            message: format!("could not serialize RON: {error}"),
        }
    })
});

fn json_ports(set: bool) -> Ports {
    let mut p = Ports::from([
        (
            "value".into(),
            PortDescriptor::input(PortType::exact(Type::Json)),
        ),
        (
            "path".into(),
            PortDescriptor::input(PortType::exact(Type::String)),
        ),
    ]);
    if set {
        p.insert(
            "replacement".into(),
            PortDescriptor::input(PortType::exact(Type::Json)),
        );
    }
    p.insert(
        "result".into(),
        PortDescriptor::output(PortType::exact(Type::Json)),
    );
    p.insert(
        if set {
            "changed".into()
        } else {
            "found".into()
        },
        PortDescriptor::output(PortType::exact(Type::Bool)),
    );
    p
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct JsonGet;
impl NodeSpec for JsonGet {
    fn category(&self) -> Option<SmolStr> { Some("Structured Data".into()) }

    fn ports(&self) -> Ports { json_ports(false) }
}
impl CpuExecute for JsonGet {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let v: serde_json::Value =
            serde_json::from_str(string_value(i, "value")?).map_err(|e| {
                ExecutionError::NodeFailed {
                    message: e.to_string(),
                }
            })?;
        let found = v.pointer(string_value(i, "path")?);
        Ok([
            (
                "result".into(),
                RuntimeValue::Cpu(PlainValue::String(
                    found
                        .cloned()
                        .unwrap_or(serde_json::Value::Null)
                        .to_string(),
                )),
            ),
            (
                "found".into(),
                RuntimeValue::Cpu(PlainValue::Bool(found.is_some())),
            ),
        ]
        .into())
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct JsonSet;
impl NodeSpec for JsonSet {
    fn category(&self) -> Option<SmolStr> { Some("Structured Data".into()) }

    fn ports(&self) -> Ports { json_ports(true) }
}
impl CpuExecute for JsonSet {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut v: serde_json::Value =
            serde_json::from_str(string_value(i, "value")?).map_err(|e| {
                ExecutionError::NodeFailed {
                    message: e.to_string(),
                }
            })?;
        let replacement = serde_json::from_str(string_value(i, "replacement")?).map_err(|e| {
            ExecutionError::NodeFailed {
                message: e.to_string(),
            }
        })?;
        let changed = if let Some(slot) = v.pointer_mut(string_value(i, "path")?) {
            *slot = replacement;
            true
        } else {
            false
        };
        Ok([
            (
                "result".into(),
                RuntimeValue::Cpu(PlainValue::String(v.to_string())),
            ),
            (
                "changed".into(),
                RuntimeValue::Cpu(PlainValue::Bool(changed)),
            ),
        ]
        .into())
    }
}

pub struct StructuredNodesPlugin;
impl Plugin for StructuredNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<ParseJson>()
            .register_type::<SerializeJson>()
            .register_type::<JsonGet>()
            .register_type::<JsonSet>()
            .register_type::<ParseRon>()
            .register_type::<SerializeRon>();
    }
}
