//! Vector processing / topology nodes: `MergeDatasets`. `Clip`/`Buffer`/`Simplify`/`MakeValid`/
//! `Dissolve`/`Overlay`/`SpatialJoin` were removed along with the `geos`/`proj` dependencies they
//! required (`design/geography/GeographyGraph.md`) -- re-add them if those libraries come back.

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use super::{geometry_util::check_column_kinds, value::{vector_input, vector_output}};
use crate::{GeoFeature, GeographyTypeSystem, PortType, Type, VectorDataset};

fn failed(message: impl Into<String>) -> ExecutionError {
    ExecutionError::NodeFailed {
        message: message.into(),
    }
}

fn dataset_ports(count: u8) -> Ports {
    (0..count.max(1))
        .map(|n| {
            (
                format!("dataset_{n}").into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            )
        })
        .collect()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MergeDatasets {
    pub dataset_count: u8,
}
impl NodeSpec for MergeDatasets {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Topology".into()) }

    fn ports(&self) -> Ports {
        let mut ports = dataset_ports(self.dataset_count);
        ports.insert(
            "result".into(),
            PortDescriptor::output(PortType::exact(Type::VectorDataset)),
        );
        ports
    }
}
impl CpuExecute for MergeDatasets {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let datasets = (0..self.dataset_count.max(1))
            .map(|n| vector_input(inputs, &format!("dataset_{n}")))
            .collect::<Result<Vec<_>, _>>()?;
        let crs = datasets
            .first()
            .map(|dataset| dataset.crs.clone())
            .unwrap_or_default();
        if datasets.iter().any(|dataset| dataset.crs != crs) {
            return Err(failed(
                "MergeDatasets requires every input to share the same CRS",
            ));
        }
        let all_features: Vec<&GeoFeature> = datasets
            .iter()
            .flat_map(|dataset| dataset.features.iter())
            .collect();
        check_column_kinds(all_features.iter().copied())?;
        let features = all_features
            .into_iter()
            .enumerate()
            .map(|(id, feature)| GeoFeature {
                id: id as u64,
                ..feature.clone()
            })
            .collect();
        vector_output("result", VectorDataset { crs, features })
    }
}

pub struct TopologyNodesPlugin;
impl Plugin for TopologyNodesPlugin {
    fn build(&self, app: &mut App) { app.register_type::<MergeDatasets>(); }
}
