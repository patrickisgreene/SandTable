//! Vector construction and editing: `Point`, `LineString`, `Polygon`, `Feature`,
//! `CollectFeatures`, `AddFeatures`, `DeleteFeatures`, `ReplaceGeometry`, `EditCoordinates`,
//! `ExplodeMultipart`, `ExtractGeometry`.

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, NodeDiagnostic, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeSpec, NodeVerify, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec, ReflectNodeVerify,
};

use super::{
    geometry_util::{GeometryFamily, explode_parts, ring_is_closed},
    value::{
        crs_input, feature_input, feature_output, field_scalar_input, geometry_input,
        geometry_output, vector_input, vector_output,
    },
};
use crate::{Coordinate, FieldKind, GeoFeature, GeoGeometry, GeographyTypeSystem, PortType, Type};

fn finite(coordinate: &Coordinate) -> bool { super::geometry_util::finite_coordinate(coordinate) }

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
}
impl NodeVerify for Point {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        (!finite(&Coordinate {
            x: self.x,
            y: self.y,
            z: self.z,
        }))
        .then(|| NodeDiagnostic::new("coordinate must be finite"))
        .into_iter()
        .collect()
    }
}
impl Default for Point {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: None,
        }
    }
}
impl NodeSpec for Point {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [(
            "geometry".into(),
            PortDescriptor::output(PortType::exact(Type::Geometry)),
        )]
        .into()
    }
}
impl CpuExecute for Point {
    fn execute(&self, _inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let coordinate = Coordinate {
            x: self.x,
            y: self.y,
            z: self.z,
        };
        if !finite(&coordinate) {
            return Err(ExecutionError::NodeFailed {
                message: "Point coordinate must be finite".into(),
            });
        }
        geometry_output("geometry", GeoGeometry::Point(coordinate))
    }
}

#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct LineString {
    pub points: Vec<Coordinate>,
}
impl NodeVerify for LineString {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        (self.points.len() < 2 || !self.points.iter().all(finite))
            .then(|| NodeDiagnostic::new("requires at least two finite coordinates"))
            .into_iter()
            .collect()
    }
}
impl Default for LineString {
    fn default() -> Self {
        Self {
            points: vec![
                Coordinate {
                    x: 0.0,
                    y: 0.0,
                    z: None,
                },
                Coordinate {
                    x: 1.0,
                    y: 0.0,
                    z: None,
                },
            ],
        }
    }
}
impl NodeSpec for LineString {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [(
            "geometry".into(),
            PortDescriptor::output(PortType::exact(Type::Geometry)),
        )]
        .into()
    }
}
impl CpuExecute for LineString {
    fn execute(&self, _inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if self.points.len() < 2 || !self.points.iter().all(finite) {
            return Err(ExecutionError::NodeFailed {
                message: "LineString requires at least 2 finite coordinates".into(),
            });
        }
        geometry_output("geometry", GeoGeometry::LineString(self.points.clone()))
    }
}

#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct Polygon {
    pub exterior: Vec<Coordinate>,
    pub holes:    Vec<Vec<Coordinate>>,
}
impl NodeVerify for Polygon {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        let valid = |ring: &[Coordinate]| ring_is_closed(ring) && ring.iter().all(finite);
        let mut diagnostics = Vec::new();
        if !valid(&self.exterior) {
            diagnostics.push(NodeDiagnostic::new(
                "exterior ring must be closed, finite, and have at least four coordinates",
            ));
        }
        diagnostics.extend(
            self.holes
                .iter()
                .enumerate()
                .filter(|(_, ring)| !valid(ring))
                .map(|(index, _)| {
                    NodeDiagnostic::new(format!(
                        "hole {index} must be closed, finite, and have at least four coordinates"
                    ))
                }),
        );
        diagnostics
    }
}
impl Default for Polygon {
    fn default() -> Self {
        let unit_square = |x: f64, y: f64| Coordinate { x, y, z: None };
        Self {
            exterior: vec![
                unit_square(0.0, 0.0),
                unit_square(1.0, 0.0),
                unit_square(1.0, 1.0),
                unit_square(0.0, 1.0),
                unit_square(0.0, 0.0),
            ],
            holes:    Vec::new(),
        }
    }
}
impl NodeSpec for Polygon {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [(
            "geometry".into(),
            PortDescriptor::output(PortType::exact(Type::Geometry)),
        )]
        .into()
    }
}
impl CpuExecute for Polygon {
    fn execute(&self, _inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let valid_ring = |ring: &[Coordinate]| ring_is_closed(ring) && ring.iter().all(finite);
        if !valid_ring(&self.exterior) {
            return Err(ExecutionError::NodeFailed {
                message:
                    "Polygon exterior ring must be closed, finite, and have at least 4 coordinates"
                        .into(),
            });
        }
        for (index, hole) in self.holes.iter().enumerate() {
            if !valid_ring(hole) {
                return Err(ExecutionError::NodeFailed {
                    message: format!(
                        "Polygon hole {index} must be closed, finite, and have at least 4 coordinates"
                    ),
                });
            }
        }
        let mut rings = vec![self.exterior.clone()];
        rings.extend(self.holes.clone());
        geometry_output("geometry", GeoGeometry::Polygon(rings))
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Feature {
    pub properties: Vec<(SmolStr, FieldKind)>,
}
impl NodeSpec for Feature {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        let mut ports: Ports = [(
            "geometry".into(),
            PortDescriptor::input(PortType::exact(Type::Geometry)),
        )]
        .into();
        for (name, kind) in &self.properties {
            ports.insert(
                name.clone(),
                PortDescriptor::input(PortType::exact(kind.ty())),
            );
        }
        ports.insert(
            "feature".into(),
            PortDescriptor::output(PortType::exact(Type::Feature)),
        );
        ports
    }
}
impl CpuExecute for Feature {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let geometry = geometry_input(inputs, "geometry")?;
        let mut properties = std::collections::BTreeMap::new();
        for (name, kind) in &self.properties {
            let value = field_scalar_input(inputs, name)?;
            if let Some(actual) = FieldKind::of(&value)
                && actual != *kind
            {
                return Err(ExecutionError::NodeFailed {
                    message: format!("property '{name}' expected {kind:?}, found {actual:?}"),
                });
            }
            properties.insert(name.clone(), value);
        }
        feature_output(
            "feature",
            GeoFeature {
                id: 0,
                geometry: Some(geometry),
                properties,
            },
        )
    }
}

fn feature_ports(count: u8) -> Ports {
    (0..count.max(1))
        .map(|n| {
            (
                format!("feature_{n}").into(),
                PortDescriptor::input(PortType::exact(Type::Feature)),
            )
        })
        .collect()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CollectFeatures {
    pub feature_count: u8,
}
impl NodeSpec for CollectFeatures {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        let mut ports = feature_ports(self.feature_count);
        ports.insert(
            "crs".into(),
            PortDescriptor::input(PortType::exact(Type::Crs)),
        );
        ports.insert(
            "dataset".into(),
            PortDescriptor::output(PortType::exact(Type::VectorDataset)),
        );
        ports
    }
}
impl CpuExecute for CollectFeatures {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let crs = crs_input(inputs, "crs")?;
        let features = (0..self.feature_count.max(1))
            .map(|n| feature_input(inputs, &format!("feature_{n}")))
            .enumerate()
            .map(|(id, feature)| {
                feature.map(|feature| GeoFeature {
                    id: id as u64,
                    ..feature
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        vector_output("dataset", crate::VectorDataset { crs, features })
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct AddFeatures {
    pub feature_count: u8,
}
impl NodeSpec for AddFeatures {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        let mut ports = feature_ports(self.feature_count);
        ports.insert(
            "dataset".into(),
            PortDescriptor::input(PortType::exact(Type::VectorDataset)),
        );
        ports.insert(
            "result".into(),
            PortDescriptor::output(PortType::exact(Type::VectorDataset)),
        );
        ports
    }
}
impl CpuExecute for AddFeatures {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        // Feature IDs remain stable when rows are deleted, so the row count is not a safe source
        // for the next ID (it could reuse an ID that is still present after a deletion).
        let start_id = match dataset.features.iter().map(|feature| feature.id).max() {
            Some(id) => id
                .checked_add(1)
                .ok_or_else(|| ExecutionError::NodeFailed {
                    message: "cannot append features because the feature ID space is exhausted"
                        .into(),
                })?,
            None => 0,
        };
        let appended = (0..self.feature_count.max(1))
            .map(|n| feature_input(inputs, &format!("feature_{n}")))
            .enumerate()
            .map(|(offset, feature)| {
                feature.and_then(|feature| {
                    let id = start_id.checked_add(offset as u64).ok_or_else(|| {
                        ExecutionError::NodeFailed {
                            message:
                                "cannot append features because the feature ID space is exhausted"
                                    .into(),
                        }
                    })?;
                    Ok(GeoFeature { id, ..feature })
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        super::geometry_util::check_column_kinds(dataset.features.iter().chain(appended.iter()))?;
        dataset.features.extend(appended);
        vector_output("result", dataset)
    }
}

fn selection_at(selection: &crate::FieldColumn, index: usize) -> bool {
    matches!(selection.0.get(index), Some(crate::FieldValue::Bool(true)))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct DeleteFeatures;
impl NodeSpec for DeleteFeatures {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "selection".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldBool)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::VectorDataset)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for DeleteFeatures {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let selection = super::value::field_array_input(inputs, "selection")?;
        if selection.0.len() != dataset.features.len() {
            return Err(ExecutionError::NodeFailed {
                message: "selection length must match the dataset's feature count".into(),
            });
        }
        let mut index = 0;
        dataset.features.retain(|_| {
            let keep = !selection_at(&selection, index);
            index += 1;
            keep
        });
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ReplaceGeometry;
impl NodeSpec for ReplaceGeometry {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "selection".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldBool)),
            ),
            (
                "geometry".into(),
                PortDescriptor::input(PortType::exact(Type::Geometry)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::VectorDataset)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ReplaceGeometry {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let selection = super::value::field_array_input(inputs, "selection")?;
        let geometry = geometry_input(inputs, "geometry")?;
        if selection.0.len() != dataset.features.len() {
            return Err(ExecutionError::NodeFailed {
                message: "selection length must match the dataset's feature count".into(),
            });
        }
        for (index, feature) in dataset.features.iter_mut().enumerate() {
            if selection_at(&selection, index) {
                feature.geometry = Some(geometry.clone());
            }
        }
        vector_output("result", dataset)
    }
}

#[derive(Debug, Clone, PartialEq, Reflect)]
pub enum CoordinateEdit {
    Insert {
        index:      usize,
        coordinate: Coordinate,
    },
    Remove {
        index: usize,
    },
    Replace {
        index:      usize,
        coordinate: Coordinate,
    },
}

fn apply_edits(
    mut sequence: Vec<Coordinate>,
    edits: &[CoordinateEdit],
) -> Result<Vec<Coordinate>, ExecutionError> {
    for edit in edits {
        match edit {
            CoordinateEdit::Insert { index, coordinate } => {
                if !finite(coordinate) {
                    return Err(ExecutionError::NodeFailed {
                        message: "inserted coordinate must be finite".into(),
                    });
                }
                if *index > sequence.len() {
                    return Err(ExecutionError::NodeFailed {
                        message: format!("insert index {index} is out of range"),
                    });
                }
                sequence.insert(*index, *coordinate);
            },
            CoordinateEdit::Remove { index } => {
                if *index >= sequence.len() {
                    return Err(ExecutionError::NodeFailed {
                        message: format!("remove index {index} is out of range"),
                    });
                }
                sequence.remove(*index);
            },
            CoordinateEdit::Replace { index, coordinate } => {
                if !finite(coordinate) {
                    return Err(ExecutionError::NodeFailed {
                        message: "replacement coordinate must be finite".into(),
                    });
                }
                let Some(slot) = sequence.get_mut(*index) else {
                    return Err(ExecutionError::NodeFailed {
                        message: format!("replace index {index} is out of range"),
                    });
                };
                *slot = *coordinate;
            },
        }
    }
    Ok(sequence)
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct EditCoordinates {
    pub edits: Vec<CoordinateEdit>,
}
impl NodeSpec for EditCoordinates {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "geometry".into(),
                PortDescriptor::input(PortType::exact(Type::Geometry)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::Geometry)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for EditCoordinates {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let geometry = geometry_input(inputs, "geometry")?;
        let result = match geometry {
            GeoGeometry::Point(coordinate) => {
                let edited = apply_edits(vec![coordinate], &self.edits)?;
                let [coordinate] = edited.try_into().map_err(|_| ExecutionError::NodeFailed {
                    message: "Point must have exactly one coordinate after edits".into(),
                })?;
                GeoGeometry::Point(coordinate)
            },
            GeoGeometry::LineString(points) => {
                let edited = apply_edits(points, &self.edits)?;
                if edited.len() < 2 {
                    return Err(ExecutionError::NodeFailed {
                        message: "LineString requires at least 2 coordinates after edits".into(),
                    });
                }
                GeoGeometry::LineString(edited)
            },
            GeoGeometry::Polygon(mut rings) => {
                if rings.is_empty() {
                    return Err(ExecutionError::NodeFailed {
                        message: "Polygon has no exterior ring".into(),
                    });
                }
                let exterior = apply_edits(rings.remove(0), &self.edits)?;
                if !ring_is_closed(&exterior) {
                    return Err(ExecutionError::NodeFailed {
                        message: "Polygon exterior ring must remain closed after edits".into(),
                    });
                }
                rings.insert(0, exterior);
                GeoGeometry::Polygon(rings)
            },
            other => {
                return Err(ExecutionError::NodeFailed {
                    message: format!(
                        "EditCoordinates only supports Point, LineString, and Polygon exteriors; use ExplodeMultipart first for {}",
                        super::geometry_util::geometry_family_name(&other)
                    ),
                });
            },
        };
        geometry_output("result", result)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ExplodeMultipart;
impl NodeSpec for ExplodeMultipart {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::VectorDataset)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ExplodeMultipart {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let mut next_id = 0u64;
        let mut features = Vec::new();
        for feature in std::mem::take(&mut dataset.features) {
            match &feature.geometry {
                None => {
                    features.push(GeoFeature {
                        id: next_id,
                        ..feature
                    });
                    next_id += 1;
                },
                Some(geometry) => {
                    for part in explode_parts(geometry) {
                        features.push(GeoFeature {
                            id:         next_id,
                            geometry:   Some(part),
                            properties: feature.properties.clone(),
                        });
                        next_id += 1;
                    }
                },
            }
        }
        dataset.features = features;
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ExtractGeometry {
    pub family: GeometryFamily,
}
impl NodeSpec for ExtractGeometry {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::VectorDataset)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ExtractGeometry {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let dataset = vector_input(inputs, "dataset")?;
        let mut next_id = 0u64;
        let mut features = Vec::new();
        for feature in &dataset.features {
            let Some(geometry) = &feature.geometry else {
                continue;
            };
            for part in explode_parts(geometry) {
                if self.family.matches(&part) {
                    features.push(GeoFeature {
                        id:         next_id,
                        geometry:   Some(part),
                        properties: feature.properties.clone(),
                    });
                    next_id += 1;
                }
            }
        }
        vector_output(
            "result",
            crate::VectorDataset {
                crs: dataset.crs,
                features,
            },
        )
    }
}

pub struct ConstructionNodesPlugin;
impl Plugin for ConstructionNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Point>()
            .register_type::<LineString>()
            .register_type::<Polygon>()
            .register_type::<Feature>()
            .register_type::<CollectFeatures>()
            .register_type::<AddFeatures>()
            .register_type::<DeleteFeatures>()
            .register_type::<ReplaceGeometry>()
            .register_type::<CoordinateEdit>()
            .register_type::<EditCoordinates>()
            .register_type::<ExplodeMultipart>()
            .register_type::<GeometryFamily>()
            .register_type::<ExtractGeometry>();
    }
}
