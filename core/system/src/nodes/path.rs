use std::path::{Component, Path, PathBuf};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::value::{array_value, output, path_value};
use crate::{PortType, Type};

fn category() -> Option<SmolStr> { Some("Path".into()) }
fn unary(output_type: Type) -> Ports {
    [
        (
            "path".into(),
            PortDescriptor::input(PortType::exact(Type::Path)),
        ),
        (
            "value".into(),
            PortDescriptor::output(PortType::exact(output_type)),
        ),
    ]
    .into()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct JoinPath;
impl NodeSpec for JoinPath {
    fn category(&self) -> Option<SmolStr> { category() }

    fn ports(&self) -> Ports {
        [
            (
                "parts".into(),
                PortDescriptor::input(PortType::exact_array(Type::Path)),
            ),
            (
                "path".into(),
                PortDescriptor::output(PortType::exact(Type::Path)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for JoinPath {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut result = PathBuf::new();
        for value in array_value(i, "parts")? {
            if let PlainValue::Path(path) = value {
                result.push(path)
            } else {
                return Err(ExecutionError::NodeFailed {
                    message: "'parts' contains a non-path value".into(),
                });
            }
        }
        Ok(output("path", PlainValue::Path(result)))
    }
}

macro_rules! path_part {
    ($name:ident, $body:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { category() }

            fn ports(&self) -> Ports {
                let mut p = unary(Type::String);
                p.insert(
                    "exists".into(),
                    PortDescriptor::output(PortType::exact(Type::Bool)),
                );
                p
            }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
                let part = ($body)(path_value(i, "path")?);
                let exists = part.is_some();
                Ok([
                    (
                        "value".into(),
                        snd_exec::RuntimeValue::Cpu(PlainValue::String(part.unwrap_or_default())),
                    ),
                    (
                        "exists".into(),
                        snd_exec::RuntimeValue::Cpu(PlainValue::Bool(exists)),
                    ),
                ]
                .into())
            }
        }
    };
}
path_part!(FileName, |p: &Path| p
    .file_name()
    .map(|v| v.to_string_lossy().into_owned()));
path_part!(PathExtension, |p: &Path| p
    .extension()
    .map(|v| v.to_string_lossy().into_owned()));

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ParentPath;
impl NodeSpec for ParentPath {
    fn category(&self) -> Option<SmolStr> { category() }

    fn ports(&self) -> Ports {
        [
            (
                "path".into(),
                PortDescriptor::input(PortType::exact(Type::Path)),
            ),
            (
                "parent".into(),
                PortDescriptor::output(PortType::exact(Type::Path)),
            ),
            (
                "exists".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ParentPath {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let parent = path_value(i, "path")?.parent();
        Ok([
            (
                "parent".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Path(
                    parent.map(Path::to_path_buf).unwrap_or_default(),
                )),
            ),
            (
                "exists".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Bool(parent.is_some())),
            ),
        ]
        .into())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct NormalizePath;
impl NodeSpec for NormalizePath {
    fn category(&self) -> Option<SmolStr> { category() }

    fn ports(&self) -> Ports {
        [
            (
                "path".into(),
                PortDescriptor::input(PortType::exact(Type::Path)),
            ),
            (
                "normalized".into(),
                PortDescriptor::output(PortType::exact(Type::Path)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for NormalizePath {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut result = PathBuf::new();
        for component in path_value(i, "path")?.components() {
            match component {
                Component::CurDir => {},
                Component::ParentDir => {
                    if !result.pop() {
                        result.push(component.as_os_str())
                    }
                },
                other => result.push(other.as_os_str()),
            }
        }
        Ok(output("normalized", PlainValue::Path(result)))
    }
}

pub struct PathNodesPlugin;
impl Plugin for PathNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<JoinPath>()
            .register_type::<ParentPath>()
            .register_type::<FileName>()
            .register_type::<PathExtension>()
            .register_type::<NormalizePath>();
    }
}
