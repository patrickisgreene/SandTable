//! Built-in Geometry node categories.

mod attributes;
mod combinators;
mod curve;
mod distribution;
mod modifiers;
mod primitives;
mod subgraph;
mod value;
mod variable;
mod volume;

pub use attributes::*;
use bevy::prelude::*;
pub use combinators::*;
pub use curve::*;
pub use distribution::*;
pub use modifiers::*;
pub use primitives::*;
use smol_str::SmolStr;
use snd_graph::{GraphTypeSystem, NodeSpec, NodeStyle, PortDescriptor, Ports, ReflectNodeSpec};
pub use subgraph::*;
pub use variable::*;
pub use volume::*;

use crate::{GeometryTypeSystem, PortType, Type};

/// The single fixed sink that defines a Geometry graph's compiled Mesh.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec)]
pub struct MeshOutput;

impl NodeSpec for MeshOutput {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Output".into()) }

    fn ports(&self) -> Ports {
        [(
            "mesh".into(),
            PortDescriptor::input(PortType::exact(Type::Mesh)),
        )]
        .into()
    }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            handle: false,
            renamable: false,
            pull_targetable: true,
            ..Default::default()
        }
    }
}

/// Registers the phased built-in Geometry node library.
pub struct GeometryNodesPlugin;

impl Plugin for GeometryNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<MeshOutput>()
            .add_plugins(PrimitiveNodesPlugin)
            .add_plugins(attributes::AttributeNodesPlugin)
            .add_plugins(modifiers::ModifierNodesPlugin)
            .add_plugins(combinators::CombinatorNodesPlugin)
            .add_plugins(distribution::DistributionNodesPlugin)
            .add_plugins(curve::CurveNodesPlugin)
            .add_plugins(volume::VolumeNodesPlugin)
            .add_plugins(subgraph::SubgraphNodesPlugin)
            .add_plugins(variable::VariableNodesPlugin);
    }
}
