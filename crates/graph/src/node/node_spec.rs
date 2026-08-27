use bevy::prelude::*;
use smol_str::SmolStr;

use super::{NodeStyle, Ports};
use crate::types::{ConversionResult, ConversionRules, PortType};

/// The main node trait used to encapsulate everything a node can do.
/// Can be created dynamically at run time using reflection.
#[reflect_trait]
pub trait NodeSpec: Reflect {
    /// Optional Tags used to sort & filter nodes.
    fn tags(&self) -> Vec<SmolStr> { vec![] }

    /// Optional Category label for this node.
    ///
    /// Used to group nodes together in the ui.
    fn category(&self) -> Option<SmolStr> { None }

    /// Optional label used in the ui for this node.
    ///
    /// Defaults to the `pretty_type_name` of the struct.
    fn label(&self) -> SmolStr { crate::node_label::<Self>().into() }

    /// List of ports this node contains.
    fn ports(&self) -> Ports { Default::default() }

    /// Style attributes used when drawing the node in the ui.
    fn style(&self) -> NodeStyle { Default::default() }

    fn negotiate_type(
        &self,
        a: PortType,
        b: PortType,
        rules: &ConversionRules,
    ) -> Option<ConversionResult> {
        rules.negotiate(&a, &b)
    }

    /// How the scheduler (see `EXECUTION.md` Phase 2) should run this node -- inline on the main
    /// thread (`Sync`, the default -- fine for anything cheap/fast), spawned via
    /// `AsyncComputeTaskPool` (`Background`, for anything slow enough to stall a frame, dispatched
    /// through `CpuExecute::execute`), or dispatched as a compute shader in the render world
    /// (`Gpu`, dispatched through `GpuExecute::prepare` -- see `graph::node::GpuExecute`).
    fn execution_kind(&self) -> ExecutionKind { ExecutionKind::Sync }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionKind {
    #[default]
    Sync,
    Background,
    Gpu,
}
