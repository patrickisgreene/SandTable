use bevy::prelude::*;
use smol_str::SmolStr;

use super::{ExecutionError, NodeSpec, PortValues};

/// Chooses which execution outputs a control-flow node activates after its value inputs resolve.
/// Ordinary side-effect nodes do not implement this trait: the scheduler activates all of their
/// execution outputs after successful CPU/GPU completion.
#[reflect_trait]
pub trait FlowExecute: NodeSpec + Send {
    fn activate(&self, inputs: &PortValues) -> Result<Vec<SmolStr>, ExecutionError>;
}
