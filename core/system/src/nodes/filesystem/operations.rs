use std::{fs, path::Path};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue};
use snd_graph::{
    CpuExecute, NodeExecutionMode, NodeSpec, PortDescriptor, PortRole, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use super::super::value::{bool_value, output, path_value, value};
use crate::{PortType, Type};

fn category() -> Option<SmolStr> { Some("FileSystem".into()) }
fn exec(input: bool) -> PortDescriptor {
    let p = if input {
        PortDescriptor::input(PortType::exact(Type::Execution))
    } else {
        PortDescriptor::output(PortType::exact(Type::Execution))
    };
    p.with_role(PortRole::Execution)
}
fn background_ports(data: &[(&str, Type)], outputs: &[(&str, Type)]) -> Ports {
    data.iter()
        .map(|(n, t)| ((*n).into(), PortDescriptor::input(PortType::exact(*t))))
        .chain(
            outputs
                .iter()
                .map(|(n, t)| ((*n).into(), PortDescriptor::output(PortType::exact(*t)))),
        )
        .collect()
}
fn mutation_ports(data: &[(&str, Type)], outputs: &[(&str, Type)]) -> Ports {
    std::iter::once(("exec".into(), exec(true)))
        .chain(
            data.iter()
                .map(|(n, t)| ((*n).into(), PortDescriptor::input(PortType::exact(*t)))),
        )
        .chain(std::iter::once(("then".into(), exec(false))))
        .chain(
            outputs
                .iter()
                .map(|(n, t)| ((*n).into(), PortDescriptor::output(PortType::exact(*t)))),
        )
        .collect()
}
fn io_error(action: &str, path: &Path, error: std::io::Error) -> ExecutionError {
    ExecutionError::NodeFailed {
        message: format!("failed to {action} {}: {error}", path.display()),
    }
}

macro_rules! background {
    ($name:ident,$ports:expr,$body:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { category() }

            fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }

            fn ports(&self) -> Ports { $ports }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> { ($body)(i) }
        }
    };
}

background!(
    ReadBytes,
    background_ports(&[("path", Type::Path)], &[("bytes", Type::Bytes)]),
    |i: &PortValues| {
        let p = path_value(i, "path")?;
        Ok(output(
            "bytes",
            PlainValue::Bytes(fs::read(p).map_err(|e| io_error("read", p, e))?),
        ))
    }
);
background!(
    WriteBytes,
    mutation_ports(
        &[
            ("path", Type::Path),
            ("bytes", Type::Bytes),
            ("overwrite", Type::Bool)
        ],
        &[("written", Type::U64)]
    ),
    |i: &PortValues| {
        let p = path_value(i, "path")?;
        let bytes = match value(i, "bytes")? {
            PlainValue::Bytes(v) => v,
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: "'bytes' is not byte data".into(),
                });
            },
        };
        if p.exists() && !bool_value(i, "overwrite")? {
            return Err(ExecutionError::NodeFailed {
                message: format!("{} already exists and overwrite is disabled", p.display()),
            });
        }
        fs::write(p, bytes).map_err(|e| io_error("write", p, e))?;
        Ok(output("written", PlainValue::Uint64(bytes.len() as u64)))
    }
);

background!(
    FileMetadata,
    background_ports(
        &[("path", Type::Path)],
        &[
            ("size", Type::U64),
            ("kind", Type::String),
            ("modified", Type::DateTime),
            ("exists", Type::Bool)
        ]
    ),
    |i: &PortValues| {
        let p = path_value(i, "path")?;
        match fs::metadata(p) {
            Ok(m) => {
                let kind = if m.is_file() {
                    "file"
                } else if m.is_dir() {
                    "directory"
                } else {
                    "other"
                };
                let modified = m
                    .modified()
                    .ok()
                    .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|v| v.as_millis() as i64)
                    .unwrap_or_default();
                let raw = snd_file::RawValue {
                    type_path: std::any::type_name::<crate::DateTimeValue>()
                        .to_string()
                        .into(),
                    bytes:     ron::ser::to_string(&crate::DateTimeValue(modified))
                        .unwrap_or_default()
                        .into_bytes(),
                };
                Ok([
                    (
                        "size".into(),
                        RuntimeValue::Cpu(PlainValue::Uint64(m.len())),
                    ),
                    (
                        "kind".into(),
                        RuntimeValue::Cpu(PlainValue::String(kind.into())),
                    ),
                    ("modified".into(), RuntimeValue::Cpu(PlainValue::Raw(raw))),
                    ("exists".into(), RuntimeValue::Cpu(PlainValue::Bool(true))),
                ]
                .into())
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok([
                ("size".into(), RuntimeValue::Cpu(PlainValue::Uint64(0))),
                (
                    "kind".into(),
                    RuntimeValue::Cpu(PlainValue::String(String::new())),
                ),
                ("modified".into(), RuntimeValue::Cpu(PlainValue::Int64(0))),
                ("exists".into(), RuntimeValue::Cpu(PlainValue::Bool(false))),
            ]
            .into()),
            Err(e) => Err(io_error("read metadata for", p, e)),
        }
    }
);

background!(
    ListDirectory,
    {
        let mut p = background_ports(&[("path", Type::Path)], &[]);
        p.insert(
            "entries".into(),
            PortDescriptor::output(PortType::exact_array(Type::Path)),
        );
        p
    },
    |i: &PortValues| {
        let p = path_value(i, "path")?;
        let entries = fs::read_dir(p)
            .map_err(|e| io_error("list", p, e))?
            .map(|e| e.map(|e| PlainValue::Path(e.path())))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| io_error("list", p, e))?;
        Ok(output("entries", PlainValue::Array(entries)))
    }
);
background!(
    CreateDirectory,
    mutation_ports(&[("path", Type::Path), ("recursive", Type::Bool)], &[]),
    |i: &PortValues| {
        let p = path_value(i, "path")?;
        if bool_value(i, "recursive")? {
            fs::create_dir_all(p)
        } else {
            fs::create_dir(p)
        }
        .map_err(|e| io_error("create directory", p, e))?;
        Ok(PortValues::new())
    }
);

fn copy_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_path(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}
background!(
    CopyPath,
    mutation_ports(
        &[
            ("from", Type::Path),
            ("to", Type::Path),
            ("overwrite", Type::Bool)
        ],
        &[]
    ),
    |i: &PortValues| {
        let from = path_value(i, "from")?;
        let to = path_value(i, "to")?;
        if to.exists() {
            if !bool_value(i, "overwrite")? {
                return Err(ExecutionError::NodeFailed {
                    message: format!("{} already exists and overwrite is disabled", to.display()),
                });
            }
            if to.is_dir() {
                fs::remove_dir_all(to).map_err(|e| io_error("replace", to, e))?;
            } else {
                fs::remove_file(to).map_err(|e| io_error("replace", to, e))?;
            }
        }
        copy_path(from, to).map_err(|e| io_error("copy", from, e))?;
        Ok(PortValues::new())
    }
);
background!(
    MovePath,
    mutation_ports(
        &[
            ("from", Type::Path),
            ("to", Type::Path),
            ("overwrite", Type::Bool)
        ],
        &[]
    ),
    |i: &PortValues| {
        let from = path_value(i, "from")?;
        let to = path_value(i, "to")?;
        if to.exists() {
            if !bool_value(i, "overwrite")? {
                return Err(ExecutionError::NodeFailed {
                    message: format!("{} already exists and overwrite is disabled", to.display()),
                });
            }
            if to.is_dir() {
                fs::remove_dir_all(to).map_err(|e| io_error("replace", to, e))?;
            } else {
                fs::remove_file(to).map_err(|e| io_error("replace", to, e))?;
            }
        }
        fs::rename(from, to).map_err(|e| io_error("move", from, e))?;
        Ok(PortValues::new())
    }
);
background!(
    DeletePath,
    mutation_ports(&[("path", Type::Path), ("recursive", Type::Bool)], &[]),
    |i: &PortValues| {
        let p = path_value(i, "path")?;
        let metadata = fs::symlink_metadata(p).map_err(|e| io_error("inspect", p, e))?;
        if metadata.is_dir() {
            if bool_value(i, "recursive")? {
                fs::remove_dir_all(p)
            } else {
                fs::remove_dir(p)
            }
        } else {
            fs::remove_file(p)
        }
        .map_err(|e| io_error("delete", p, e))?;
        Ok(PortValues::new())
    }
);
