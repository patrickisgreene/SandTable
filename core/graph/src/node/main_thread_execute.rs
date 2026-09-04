use std::collections::BTreeMap;

use bevy::prelude::*;
use snd_app::core::VariableId;
use snd_file::{GraphRef, RawValue};

use super::{ExecutionError, NodeSpec, PortValues};

/// Main-world services available to nodes that must inspect assets or the shared variable pool.
/// Keeping this context explicit prevents ordinary `CpuExecute` implementations from acquiring
/// arbitrary ECS access and preserves their background-thread safety.
pub struct MainThreadExecutionContext<'a> {
    pub images:        &'a mut Assets<Image>,
    pub variables:     &'a mut BTreeMap<VariableId, RawValue>,
    /// Resolves and caches a compile-kind graph without exposing the rest of the ECS world.
    pub compile_graph: &'a mut dyn FnMut(
        GraphRef,
        &mut BTreeMap<VariableId, RawValue>,
    ) -> Result<RawValue, ExecutionError>,
}

#[reflect_trait]
pub trait MainThreadExecute: NodeSpec + Send {
    fn execute(
        &self,
        inputs: &PortValues,
        context: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError>;
}
