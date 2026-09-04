use bevy::prelude::*;
use snd_app::core::{Variable, VariableId};

use super::NodeSpec;

/// Object-safe contract implemented by every graph type's variable input/output nodes.
#[reflect_trait]
pub trait VariableNodeSpec: NodeSpec {
    fn variable_id(&self) -> VariableId;
    fn accepts_variable(&self, variable: &Variable) -> bool;
    /// Updates the node's stable selection and graph-local port type. Returns whether it changed.
    fn sync_variable(&mut self, variable: &Variable) -> bool;
}
