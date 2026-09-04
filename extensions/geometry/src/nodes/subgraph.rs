use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::GraphNodeId;
use snd_graph::{
    GraphTypeSystem, NodeSpec, PortDescriptor, Ports, ReflectNodeSpec, ReflectSubgraphBoundary,
    ReflectSubgraphSpec, SubgraphBoundary, SubgraphBoundaryDirection, SubgraphSpec,
};

use crate::{GeometryTypeSystem, PortType, Type};

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, SubgraphSpec)]
pub struct Subgraph {
    pub graph_id: Option<GraphNodeId>,
    pub name:     SmolStr,
    pub inputs:   BTreeMap<SmolStr, Type>,
    pub outputs:  BTreeMap<SmolStr, Type>,
}

impl SubgraphSpec for Subgraph {
    fn as_node_spec(&self) -> &dyn NodeSpec { self }

    fn graph_id(&self) -> Option<GraphNodeId> { self.graph_id }

    fn set_graph_id(&mut self, graph_id: GraphNodeId) { self.graph_id = Some(graph_id); }

    fn interface(&self) -> (BTreeMap<SmolStr, SmolStr>, BTreeMap<SmolStr, SmolStr>) {
        let erase = |ports: &BTreeMap<SmolStr, Type>| {
            ports
                .iter()
                .map(|(name, ty)| (name.clone(), ty.to_string().into()))
                .collect()
        };
        (erase(&self.inputs), erase(&self.outputs))
    }

    fn set_interface(
        &mut self,
        inputs: BTreeMap<SmolStr, SmolStr>,
        outputs: BTreeMap<SmolStr, SmolStr>,
    ) {
        let restore = |ports: BTreeMap<SmolStr, SmolStr>| {
            ports
                .into_iter()
                .filter_map(|(name, ty)| ty.parse().ok().map(|ty| (name, ty)))
                .collect()
        };
        self.inputs = restore(inputs);
        self.outputs = restore(outputs);
    }
}

impl NodeSpec for Subgraph {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Subgraph".into()) }

    fn label(&self) -> SmolStr {
        if self.name.is_empty() {
            "Subgraph".into()
        } else {
            self.name.clone()
        }
    }

    fn ports(&self) -> Ports {
        self.inputs
            .iter()
            .map(|(name, ty)| (name.clone(), PortDescriptor::input(PortType::exact(*ty))))
            .chain(
                self.outputs
                    .iter()
                    .map(|(name, ty)| (name.clone(), PortDescriptor::output(PortType::exact(*ty)))),
            )
            .collect()
    }
}

macro_rules! boundary {
    ($name:ident, $direction:ident, $descriptor:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, SubgraphBoundary)]
        pub struct $name {
            pub name: SmolStr,
            pub ty:   Type,
        }
        impl Default for $name {
            fn default() -> Self {
                Self {
                    name: "value".into(),
                    ty:   Type::Mesh,
                }
            }
        }
        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

            fn category(&self) -> Option<SmolStr> { Some("Subgraph".into()) }

            fn label(&self) -> SmolStr { self.name.clone() }

            fn ports(&self) -> Ports {
                [(
                    self.name.clone(),
                    PortDescriptor::$descriptor(PortType::exact(self.ty)),
                )]
                .into()
            }
        }
        impl SubgraphBoundary for $name {
            fn boundary_name(&self) -> &SmolStr { &self.name }

            fn boundary_type(&self) -> SmolStr { self.ty.to_string().into() }

            fn boundary_direction(&self) -> SubgraphBoundaryDirection {
                SubgraphBoundaryDirection::$direction
            }
        }
    };
}

boundary!(SubgraphInput, Input, output);
boundary!(SubgraphOutput, Output, input);

pub struct SubgraphNodesPlugin;
impl Plugin for SubgraphNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Subgraph>()
            .register_type::<SubgraphInput>()
            .register_type::<SubgraphOutput>();
    }
}
