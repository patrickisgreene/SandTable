use std::collections::BTreeMap;

use smol_str::SmolStr;
use sndfile::SndData;

use super::ExecutionError;

/// A value flowing over a port at execution time -- distinct from `SndData` (the storage/
/// serialization format a node's own properties are persisted as) and from `Type`/`PortDescriptor`
/// (a port's *declared* type, not any particular run's actual value on it).
///
/// No `Image` variant yet -- nothing in `src/nodes/` produces or consumes an image. When the first
/// image-producing node is added, it should be a `Image(ImageValue)` variant wrapping a small
/// `ImageValue` newtype around `Handle<Image>`, not the handle directly -- see `EXECUTION.md`'s
/// Images note for why.
///
/// `Clone` so the scheduler (`execution::scheduler`) can copy an already-`Done` upstream node's
/// output into however many downstream nodes read that same port, without moving it out of
/// `RunQueue::outputs`.
#[derive(Debug, Clone)]
pub enum RuntimeValue {
    Cpu(SndData),
}

/// A node's runtime input/output values, keyed by port name -- matches the
/// `BTreeMap<SmolStr, PortDescriptor>` convention `node::Ports` already uses, so a node's declared
/// ports and its runtime values line up 1:1 by name.
pub type PortValues = BTreeMap<SmolStr, RuntimeValue>;

/// Looks up `port` in `inputs`, unwrapped down to the underlying [`SndData`] -- every `CpuExecute`
/// impl's first step for each of its declared input ports (see `nodes::math_operation` etc.),
/// centralized here since it's identical across every node type: a missing port is always
/// [`ExecutionError::MissingInput`], never a silent default.
pub fn input<'a>(inputs: &'a PortValues, port: &str) -> Result<&'a SndData, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Cpu(data)) => Ok(data),
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}
