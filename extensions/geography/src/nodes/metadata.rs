//! Metadata and CRS nodes: `GetCrs`, `GetBounds`, `GetSchema`, `AssignCrs`. `Reproject` was removed
//! along with the `proj` dependency it required (`design/geography/GeographyGraph.md`) -- re-add it
//! if that library comes back.
//!
//! Named `GetCrs`/`GetBounds`/`GetSchema` rather than the design doc's bare `Crs`/`Bounds`/
//! `Schema` because those identifiers are already the crate's data-representation types
//! (`crate::Crs`, `crate::Bounds`, `crate::Schema`), and `lib.rs` re-exports every node type via
//! `pub use nodes::*`.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
};

use super::{
    raster_util,
    value::{bounds_output, crs_input, dataset_input, schema_output},
};
use crate::{
    BandSchema, Bounds, Coordinate, FieldKind, GeoDataset, GeographyTypeSystem, PortType,
    RasterSchema, Schema, Type, VectorSchema,
};

fn dataset_ports() -> Ports {
    [(
        "dataset".into(),
        PortDescriptor::input(PortType::category("Geography/Dataset")),
    )]
    .into()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GetCrs;
impl NodeSpec for GetCrs {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Metadata".into()) }

    fn ports(&self) -> Ports {
        let mut ports = dataset_ports();
        ports.insert(
            "crs".into(),
            PortDescriptor::output(PortType::exact(Type::Crs)),
        );
        ports
    }
}
impl CpuExecute for GetCrs {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let dataset = dataset_input(inputs, "dataset")?;
        super::value::crs_output("crs", dataset.crs().clone())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GetBounds;
impl NodeSpec for GetBounds {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Metadata".into()) }

    fn ports(&self) -> Ports {
        let mut ports = dataset_ports();
        ports.insert(
            "bounds".into(),
            PortDescriptor::output(PortType::exact(Type::Bounds)),
        );
        ports
    }
}
impl CpuExecute for GetBounds {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let bounds = match dataset_input(inputs, "dataset")? {
            GeoDataset::Vector(dataset) => {
                let mut coordinates = Vec::new();
                for feature in &dataset.features {
                    if let Some(geometry) = &feature.geometry {
                        super::geometry_util::flatten_coordinates(geometry, &mut coordinates);
                    }
                }
                let Some(first) = coordinates.first().copied() else {
                    return Err(ExecutionError::NodeFailed {
                        message: "dataset has no features with geometry".into(),
                    });
                };
                let (mut min, mut max) = (first, first);
                for coordinate in &coordinates[1..] {
                    min.x = min.x.min(coordinate.x);
                    min.y = min.y.min(coordinate.y);
                    max.x = max.x.max(coordinate.x);
                    max.y = max.y.max(coordinate.y);
                    match (min.z, coordinate.z) {
                        (Some(current), Some(value)) => min.z = Some(current.min(value)),
                        (None, Some(value)) => min.z = Some(value),
                        _ => {},
                    }
                    match (max.z, coordinate.z) {
                        (Some(current), Some(value)) => max.z = Some(current.max(value)),
                        (None, Some(value)) => max.z = Some(value),
                        _ => {},
                    }
                }
                Bounds { min, max }
            },
            GeoDataset::Raster(layer) => {
                let (min, max) =
                    raster_util::raster_bounds(&layer.transform, layer.width, layer.height);
                Bounds {
                    min: Coordinate {
                        x: min.x,
                        y: min.y,
                        z: None,
                    },
                    max: Coordinate {
                        x: max.x,
                        y: max.y,
                        z: None,
                    },
                }
            },
        };
        bounds_output("bounds", bounds)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GetSchema;
impl NodeSpec for GetSchema {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Metadata".into()) }

    fn ports(&self) -> Ports {
        let mut ports = dataset_ports();
        ports.insert(
            "schema".into(),
            PortDescriptor::output(PortType::exact(Type::Schema)),
        );
        ports
    }
}
impl CpuExecute for GetSchema {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let schema = match dataset_input(inputs, "dataset")? {
            GeoDataset::Vector(dataset) => {
                let mut kinds: BTreeMap<SmolStr, FieldKind> = BTreeMap::new();
                let mut nullable: BTreeSet<SmolStr> = BTreeSet::new();
                let names: BTreeSet<SmolStr> = dataset
                    .features
                    .iter()
                    .flat_map(|feature| feature.properties.keys().cloned())
                    .collect();
                for name in &names {
                    for feature in &dataset.features {
                        match feature.properties.get(name) {
                            None => {
                                nullable.insert(name.clone());
                            },
                            Some(crate::FieldValue::Null) => {
                                nullable.insert(name.clone());
                            },
                            Some(value) => {
                                if let Some(kind) = FieldKind::of(value) {
                                    match kinds.get(name) {
                                        None => {
                                            kinds.insert(name.clone(), kind);
                                        },
                                        Some(existing) if *existing != kind => {
                                            return Err(ExecutionError::NodeFailed {
                                                message: format!(
                                                    "column '{name}' has conflicting kinds {existing:?} and {kind:?}"
                                                ),
                                            });
                                        },
                                        _ => {},
                                    }
                                }
                            },
                        }
                    }
                }
                Schema::Vector(VectorSchema {
                    columns: names
                        .into_iter()
                        .map(|name| crate::ColumnSchema {
                            nullable: nullable.contains(&name),
                            kind: kinds.get(&name).copied(),
                            name,
                        })
                        .collect(),
                })
            },
            GeoDataset::Raster(layer) => Schema::Raster(RasterSchema {
                width:  layer.width,
                height: layer.height,
                bands:  layer
                    .bands
                    .iter()
                    .map(|band| BandSchema {
                        name:        band.name.clone(),
                        sample_type: band.samples.sample_type(),
                        has_no_data: band.no_data.is_some(),
                    })
                    .collect(),
            }),
        };
        schema_output("schema", schema)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct AssignCrs;
impl NodeSpec for AssignCrs {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Metadata".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::category("Geography/Dataset")),
            ),
            (
                "crs".into(),
                PortDescriptor::input(PortType::exact(Type::Crs)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::category("Geography/Dataset")),
            ),
        ]
        .into()
    }
}
impl CpuExecute for AssignCrs {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let crs = crs_input(inputs, "crs")?;
        let result = match dataset_input(inputs, "dataset")? {
            GeoDataset::Vector(mut dataset) => {
                crate::assign_crs(&mut dataset, crs);
                GeoDataset::Vector(dataset)
            },
            GeoDataset::Raster(mut layer) => {
                crate::assign_raster_crs(&mut layer, crs);
                GeoDataset::Raster(layer)
            },
        };
        super::value::dataset_output("result", result)
    }
}

pub struct MetadataNodesPlugin;
impl Plugin for MetadataNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<GetCrs>()
            .register_type::<GetBounds>()
            .register_type::<GetSchema>()
            .register_type::<AssignCrs>();
    }
}
