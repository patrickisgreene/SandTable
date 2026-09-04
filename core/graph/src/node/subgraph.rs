use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::GraphNodeId;

use super::NodeSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubgraphBoundaryDirection {
    Input,
    Output,
}

/// Graph-Type-neutral contract used by the editor and recursive compiler. Concrete Graph Types
/// retain ownership of their type enums; stable display keys cross this erased boundary.
#[reflect_trait]
pub trait SubgraphSpec: NodeSpec + Send {
    fn as_node_spec(&self) -> &dyn NodeSpec;
    fn graph_id(&self) -> Option<GraphNodeId>;
    fn set_graph_id(&mut self, graph_id: GraphNodeId);
    /// Graph Type assigned to the owned child. Ordinary subgraphs inherit their parent's type;
    /// bridge nodes override this to host a different Graph Type.
    fn child_graph_type(&self) -> &str { self.graph_type() }
    /// Additional metadata installed when the child graph is created.
    fn child_graph_attributes(&self) -> BTreeMap<SmolStr, snd_file::RawValue> { BTreeMap::new() }
    fn interface(&self) -> (BTreeMap<SmolStr, SmolStr>, BTreeMap<SmolStr, SmolStr>);
    fn set_interface(
        &mut self,
        inputs: BTreeMap<SmolStr, SmolStr>,
        outputs: BTreeMap<SmolStr, SmolStr>,
    );
}

#[reflect_trait]
pub trait SubgraphBoundary: NodeSpec + Send {
    fn boundary_name(&self) -> &SmolStr;
    fn boundary_type(&self) -> SmolStr;
    fn boundary_direction(&self) -> SubgraphBoundaryDirection;
}

/// A node that owns multiple, semantically named child graphs.
///
/// Unlike [`SubgraphSpec`], these graphs are structured regions of the node rather than dynamic
/// input/output interfaces. Region keys are stable persisted identities such as `then`, `else`,
/// or `body`; the editor owns allocation and lifecycle of the corresponding graph ids.
#[reflect_trait]
pub trait OwnedGraphRegions: NodeSpec + Send {
    fn as_node_spec(&self) -> &dyn NodeSpec;
    fn regions(&self) -> BTreeMap<SmolStr, Option<GraphNodeId>>;
    fn set_region_graph_id(&mut self, region: &str, graph_id: GraphNodeId) -> bool;

    /// Returns the authoritative value interface for a structured region, when it has one.
    /// Branch-only regions such as `If::then` and `If::else` intentionally return `None`.
    fn region_interface(&self, _region: &str) -> Option<BTreeMap<SmolStr, SmolStr>> { None }
}

/// A boundary node whose dynamic ports mirror an interface declared by its owning structured
/// control-flow node. The editor refreshes these cached ports before opening the region.
#[reflect_trait]
pub trait OwnedRegionBoundary: NodeSpec + Send {
    fn as_node_spec(&self) -> &dyn NodeSpec;
    fn region(&self) -> &str;
    fn set_interface(&mut self, interface: BTreeMap<SmolStr, SmolStr>);
}
