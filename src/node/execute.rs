use bevy::prelude::*;

use super::NodeSpec;
use crate::execution::{ExecutionError, PortValues};

/// A node's own CPU execution behavior -- opted into via `#[reflect(CpuExecute)]` alongside
/// `#[reflect(NodeSpec)]`, looked up through the type registry the same way `NodeRegistry` already
/// looks up `ReflectNodeSpec` (see `NodeRegistry::get_cpu_execute`). Not every `NodeSpec` needs to
/// implement this -- a node with no runtime behavior (e.g. a passthrough or organizational node)
/// simply has no `ReflectCpuExecute` registered for it.
///
/// `Send` so a reconstructed `Box<dyn CpuExecute>` can be moved into an `AsyncComputeTaskPool`
/// future for `ExecutionKind::Background` nodes (see `execution::scheduler::dispatch_ready_nodes`)
/// -- every node's own fields are plain owned data, so this costs real implementations nothing.
#[reflect_trait]
pub trait CpuExecute: NodeSpec + Send {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError>;
}
