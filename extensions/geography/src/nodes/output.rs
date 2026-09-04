//! Required artifact boundary for a Geography graph.

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_graph::{GraphTypeSystem, NodeSpec, PortDescriptor, Ports, ReflectNodeSpec};

use crate::{GeographyTypeSystem, PortType, Type};

/// The single required pull target of a Geography graph.
///
/// `VectorDataset` and `RasterLayer` connect through the Geography type system's lossless cast to
/// `GeoDataset`. The compiler reads this boundary directly; the node is never CPU-executed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec)]
pub struct GeographyOutput;

impl NodeSpec for GeographyOutput {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Output".into()) }

    fn ports(&self) -> Ports {
        [(
            "dataset".into(),
            PortDescriptor::input(PortType::exact(Type::GeoDataset)),
        )]
        .into()
    }
}

pub struct OutputNodesPlugin;

impl Plugin for OutputNodesPlugin {
    fn build(&self, app: &mut App) { app.register_type::<GeographyOutput>(); }
}
