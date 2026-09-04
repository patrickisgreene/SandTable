//! Geometry-graph nodes that consume compiled Geography artifacts through `GraphRef` literals.

use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, NodeDiagnostic, PlainValue, PortValues, RuntimeValue};
use snd_geometry::{
    AttributeDomain, AttributeValues, GeometryAttributes, GeometryCurve, GeometryMesh,
    GeometryPoints, GeometryTypeSystem, GeometryValue, POSITION_ATTRIBUTE, SOURCE_FEATURE_ID,
};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeSpec, NodeVerify, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec, ReflectNodeVerify,
};

use super::raster_util;
use crate::{FieldValue, GeoDataset, GeoGeometry, RasterSamples};

fn failed(message: impl Into<String>) -> ExecutionError {
    ExecutionError::NodeFailed {
        message: message.into(),
    }
}

fn bridge_ports(output: snd_geometry::Type) -> Ports {
    [
        (
            "geography".into(),
            PortDescriptor::input(snd_geometry::PortType::exact(snd_geometry::Type::GraphRef)),
        ),
        (
            "geometry".into(),
            PortDescriptor::output(snd_geometry::PortType::exact(output)),
        ),
    ]
    .into()
}

fn artifact(inputs: &PortValues) -> Result<GeoDataset, ExecutionError> {
    let Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) = inputs.get("geography") else {
        return Err(failed("'geography' did not resolve to a compiled artifact"));
    };
    GeoDataset::from_raw_value(raw).map_err(failed)
}

fn geometry_output(value: GeometryValue) -> Result<PortValues, ExecutionError> {
    value
        .validate()
        .map_err(|errors| failed(format!("bridge produced invalid Geometry: {errors:?}")))?;
    let raw = value.to_raw_value().map_err(failed)?;
    Ok([("geometry".into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into())
}

fn position(coordinate: crate::Coordinate) -> Result<Vec3, ExecutionError> {
    let value = Vec3::new(
        coordinate.x as f32,
        coordinate.y as f32,
        coordinate.z.unwrap_or(0.0) as f32,
    );
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| failed("geographic coordinate is outside Geometry's finite f32 range"))
}

fn point_attributes(positions: Vec<Vec3>, ids: Vec<u64>) -> GeometryAttributes {
    let mut attributes = GeometryAttributes::default();
    attributes.insert(
        POSITION_ATTRIBUTE,
        AttributeDomain::Point,
        AttributeValues::Vec3F32(positions),
    );
    attributes.insert(
        SOURCE_FEATURE_ID,
        AttributeDomain::Point,
        AttributeValues::U64(ids),
    );
    attributes
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GeoPoints;

impl NodeSpec for GeoPoints {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Geography".into()) }

    fn ports(&self) -> Ports { bridge_ports(snd_geometry::Type::Points) }
}

impl CpuExecute for GeoPoints {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let GeoDataset::Vector(dataset) = artifact(inputs)? else {
            return Err(failed("GeoPoints requires a vector Geography artifact"));
        };
        let mut positions = Vec::new();
        let mut ids = Vec::new();
        for feature in dataset.features {
            match feature.geometry {
                Some(GeoGeometry::Point(point)) => {
                    positions.push(position(point)?);
                    ids.push(feature.id);
                },
                Some(GeoGeometry::MultiPoint(points)) => {
                    for point in points {
                        positions.push(position(point)?);
                        ids.push(feature.id);
                    }
                },
                None => {},
                Some(other) => {
                    return Err(failed(format!(
                        "feature {} is {}, not point geometry",
                        feature.id,
                        super::geometry_util::geometry_family_name(&other)
                    )));
                },
            }
        }
        geometry_output(GeometryValue::Points(GeometryPoints {
            attributes: point_attributes(positions, ids),
        }))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GeoCurves;

impl NodeSpec for GeoCurves {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Geography".into()) }

    fn ports(&self) -> Ports { bridge_ports(snd_geometry::Type::Curve) }
}

impl CpuExecute for GeoCurves {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let GeoDataset::Vector(dataset) = artifact(inputs)? else {
            return Err(failed("GeoCurves requires a vector Geography artifact"));
        };
        let mut positions = Vec::new();
        let mut ids = Vec::new();
        let mut offsets = vec![0];
        for feature in dataset.features {
            let lines = match feature.geometry {
                Some(GeoGeometry::LineString(line)) => vec![line],
                Some(GeoGeometry::MultiLineString(lines)) => lines,
                None => continue,
                Some(other) => {
                    return Err(failed(format!(
                        "feature {} is {}, not line geometry",
                        feature.id,
                        super::geometry_util::geometry_family_name(&other)
                    )));
                },
            };
            for line in lines {
                if line.len() < 2 {
                    return Err(failed(format!(
                        "feature {} has a line with fewer than 2 points",
                        feature.id
                    )));
                }
                for point in line {
                    positions.push(position(point)?);
                    ids.push(feature.id);
                }
                offsets.push(
                    u32::try_from(positions.len())
                        .map_err(|_| failed("curve point count exceeds u32"))?,
                );
            }
        }
        geometry_output(GeometryValue::Curve(GeometryCurve {
            cyclic:         vec![false; offsets.len().saturating_sub(1)],
            spline_offsets: offsets,
            attributes:     point_attributes(positions, ids),
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct RasterToTerrain {
    pub band:           SmolStr,
    pub vertical_scale: f32,
}
impl NodeVerify for RasterToTerrain {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        let mut diagnostics = Vec::new();
        if self.band.is_empty() {
            diagnostics.push(NodeDiagnostic::new("elevation band cannot be empty"));
        }
        if !self.vertical_scale.is_finite() {
            diagnostics.push(NodeDiagnostic::new("vertical scale must be finite"));
        }
        diagnostics
    }
}

impl Default for RasterToTerrain {
    fn default() -> Self {
        Self {
            band:           "band_1".into(),
            vertical_scale: 1.0,
        }
    }
}

impl NodeSpec for RasterToTerrain {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Geography".into()) }

    fn ports(&self) -> Ports { bridge_ports(snd_geometry::Type::Mesh) }
}

impl CpuExecute for RasterToTerrain {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let GeoDataset::Raster(raster) = artifact(inputs)? else {
            return Err(failed(
                "RasterToTerrain requires a raster Geography artifact",
            ));
        };
        if !self.vertical_scale.is_finite() {
            return Err(failed("vertical scale must be finite"));
        }
        let band = raster
            .bands
            .iter()
            .find(|band| band.name == self.band)
            .ok_or_else(|| failed(format!("raster has no band '{}'", self.band)))?;
        let expected = (raster.width as usize)
            .checked_mul(raster.height as usize)
            .ok_or_else(|| failed("raster dimensions exceed the address space"))?;
        if sample_len(&band.samples) != expected {
            return Err(failed(
                "raster band sample count does not match its dimensions",
            ));
        }
        let mut positions = Vec::new();
        let mut point_indices = vec![None; expected];
        for row in 0..raster.height {
            for col in 0..raster.width {
                let sample_index = (row * raster.width + col) as usize;
                let height = sample(&band.samples, sample_index);
                if raster_util::is_no_data(height, band.no_data) {
                    continue;
                }
                let xy =
                    raster_util::forward(&raster.transform, col as f64 + 0.5, row as f64 + 0.5);
                let point = Vec3::new(
                    xy.x as f32,
                    xy.y as f32,
                    height as f32 * self.vertical_scale,
                );
                if !point.is_finite() {
                    return Err(failed("terrain contains a non-finite position"));
                }
                let index = u32::try_from(positions.len())
                    .map_err(|_| failed("terrain point count exceeds u32"))?;
                point_indices[sample_index] = Some(index);
                positions.push(point);
            }
        }
        let mut corners = Vec::new();
        let mut offsets = vec![0];
        for row in 0..raster.height.saturating_sub(1) {
            for col in 0..raster.width.saturating_sub(1) {
                let at = |c: u32, r: u32| point_indices[(r * raster.width + c) as usize];
                let (Some(a), Some(b), Some(c), Some(d)) = (
                    at(col, row),
                    at(col + 1, row),
                    at(col + 1, row + 1),
                    at(col, row + 1),
                ) else {
                    continue;
                };
                corners.extend([a, b, c, a, c, d]);
                let end = u32::try_from(corners.len())
                    .map_err(|_| failed("terrain corner count exceeds u32"))?;
                offsets.extend([end - 3, end]);
            }
        }
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(positions),
        );
        geometry_output(GeometryValue::Mesh(GeometryMesh {
            face_offsets: offsets,
            corner_vertex_indices: corners,
            attributes,
        }))
    }
}

fn sample_len(samples: &RasterSamples) -> usize {
    match samples {
        RasterSamples::U8(v) => v.len(),
        RasterSamples::I16(v) => v.len(),
        RasterSamples::U16(v) => v.len(),
        RasterSamples::F32(v) => v.len(),
        RasterSamples::F64(v) => v.len(),
    }
}
fn sample(samples: &RasterSamples, index: usize) -> f64 {
    match samples {
        RasterSamples::U8(v) => v[index] as f64,
        RasterSamples::I16(v) => v[index] as f64,
        RasterSamples::U16(v) => v[index] as f64,
        RasterSamples::F32(v) => v[index] as f64,
        RasterSamples::F64(v) => v[index],
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum GeoPropertyKind {
    #[default]
    Bool,
    I64,
    F64,
    String,
    Date,
    Json,
}

impl GeoPropertyKind {
    fn ty(self) -> snd_geometry::Type {
        match self {
            Self::Bool => snd_geometry::Type::Bool,
            Self::I64 => snd_geometry::Type::I64,
            Self::F64 => snd_geometry::Type::F64,
            Self::String | Self::Date | Self::Json => snd_geometry::Type::String,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct GeoProperty {
    pub name: SmolStr,
    pub kind: GeoPropertyKind,
}
impl NodeVerify for GeoProperty {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        self.name
            .is_empty()
            .then(|| NodeDiagnostic::new("property name cannot be empty"))
            .into_iter()
            .collect()
    }
}

impl NodeSpec for GeoProperty {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Geography".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "geography".into(),
                PortDescriptor::input(snd_geometry::PortType::exact(snd_geometry::Type::GraphRef)),
            ),
            (
                "geometry".into(),
                PortDescriptor::input(snd_geometry::PortType::any()),
            ),
            (
                "value".into(),
                PortDescriptor::output(snd_geometry::PortType::exact_array(self.kind.ty())),
            ),
        ]
        .into()
    }
}

impl CpuExecute for GeoProperty {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let GeoDataset::Vector(dataset) = artifact(inputs)? else {
            return Err(failed("GeoProperty requires a vector Geography artifact"));
        };
        let Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) = inputs.get("geometry") else {
            return Err(failed("'geometry' is not a Geometry value"));
        };
        let geometry = GeometryValue::from_raw_value(raw).map_err(failed)?;
        let ids = source_ids(&geometry)?;
        let features: BTreeMap<_, _> = dataset
            .features
            .iter()
            .map(|feature| (feature.id, feature))
            .collect();
        let mut values = Vec::with_capacity(ids.len());
        let mut diagnostics = Vec::new();
        for id in ids {
            let value = features
                .get(&id)
                .and_then(|feature| feature.properties.get(&self.name))
                .unwrap_or(&FieldValue::Null);
            match property_value(value, self.kind) {
                Ok(value) => values.push(value),
                Err(error) => diagnostics.push(
                    NodeDiagnostic::new(error.to_string()).for_subject("feature", id.to_string()),
                ),
            }
        }
        if !diagnostics.is_empty() {
            return Err(ExecutionError::Diagnostics { diagnostics });
        }
        Ok([("value".into(), RuntimeValue::Cpu(PlainValue::Array(values)))].into())
    }
}

fn source_ids(value: &GeometryValue) -> Result<Vec<u64>, ExecutionError> {
    let (attributes, domain) = match value {
        GeometryValue::Points(value) => (&value.attributes, AttributeDomain::Point),
        GeometryValue::Curve(value) => (&value.attributes, AttributeDomain::Point),
        GeometryValue::Mesh(value) => (&value.attributes, AttributeDomain::Face),
        GeometryValue::Volume(_) => return Err(failed("GeoProperty does not support Volumes")),
    };
    match attributes.get(SOURCE_FEATURE_ID, domain) {
        Some(AttributeValues::U64(ids)) => Ok(ids.clone()),
        _ => Err(failed(
            "geometry has no compatible source_feature_id attribute",
        )),
    }
}

fn property_value(value: &FieldValue, kind: GeoPropertyKind) -> Result<PlainValue, ExecutionError> {
    match (value, kind) {
        (FieldValue::Null, GeoPropertyKind::Bool) => Ok(PlainValue::Bool(false)),
        (FieldValue::Null, GeoPropertyKind::I64) => Ok(PlainValue::Int64(0)),
        (FieldValue::Null, GeoPropertyKind::F64) => Ok(PlainValue::Double(0.0)),
        (FieldValue::Null, _) => Ok(PlainValue::String(String::new())),
        (FieldValue::Bool(v), GeoPropertyKind::Bool) => Ok(PlainValue::Bool(*v)),
        (FieldValue::I64(v), GeoPropertyKind::I64) => Ok(PlainValue::Int64(*v)),
        (FieldValue::F64(v), GeoPropertyKind::F64) => Ok(PlainValue::Double(*v)),
        (FieldValue::Text(v), GeoPropertyKind::String)
        | (FieldValue::Date(v), GeoPropertyKind::Date) => Ok(PlainValue::String(v.to_string())),
        (FieldValue::Json(v), GeoPropertyKind::Json) => Ok(PlainValue::String(v.clone())),
        (value, kind) => Err(failed(format!(
            "property value {value:?} is incompatible with {kind:?}"
        ))),
    }
}

pub struct GeographyBridgeNodesPlugin;
impl Plugin for GeographyBridgeNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<GeoPoints>()
            .register_type::<GeoCurves>()
            .register_type::<RasterToTerrain>()
            .register_type::<GeoPropertyKind>()
            .register_type::<GeoProperty>();
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::DVec2;

    use super::*;
    use crate::{
        Coordinate, Crs, GeoFeature, GridTransform, RasterBand, RasterLayer, VectorDataset,
    };

    fn inputs(dataset: GeoDataset) -> PortValues {
        [(
            "geography".into(),
            RuntimeValue::Cpu(PlainValue::Raw(dataset.to_raw_value().unwrap())),
        )]
        .into()
    }

    fn output_value(outputs: &PortValues) -> GeometryValue {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["geometry"] else {
            panic!("bridge did not return a Geometry value")
        };
        GeometryValue::from_raw_value(raw).unwrap()
    }

    #[test]
    fn points_bridge_preserves_source_feature_ids() {
        let dataset = GeoDataset::Vector(VectorDataset {
            crs:      Crs::Epsg(4326),
            features: vec![GeoFeature {
                id:         17,
                geometry:   Some(GeoGeometry::MultiPoint(vec![
                    Coordinate {
                        x: 1.0,
                        y: 2.0,
                        z: None,
                    },
                    Coordinate {
                        x: 3.0,
                        y: 4.0,
                        z: Some(5.0),
                    },
                ])),
                properties: BTreeMap::new(),
            }],
        });
        let value = output_value(&GeoPoints.execute(&inputs(dataset)).unwrap());
        let GeometryValue::Points(points) = value else {
            panic!("expected points")
        };
        assert_eq!(
            points
                .attributes
                .get(SOURCE_FEATURE_ID, AttributeDomain::Point),
            Some(&AttributeValues::U64(vec![17, 17]))
        );
        points.validate().unwrap();
    }

    #[test]
    fn terrain_bridge_turns_nodata_into_mesh_holes() {
        let raster = RasterLayer {
            crs:       Crs::Epsg(3857),
            width:     2,
            height:    2,
            transform: GridTransform {
                origin:     DVec2::ZERO,
                pixel_size: DVec2::ONE,
                rotation:   DVec2::ZERO,
            },
            bands:     vec![RasterBand {
                name:    "height".into(),
                no_data: Some(-9999.0),
                samples: RasterSamples::F64(vec![1.0, 2.0, 3.0, -9999.0]),
            }],
        };
        let bridge = RasterToTerrain {
            band:           "height".into(),
            vertical_scale: 2.0,
        };
        let value = output_value(&bridge.execute(&inputs(GeoDataset::Raster(raster))).unwrap());
        let GeometryValue::Mesh(mesh) = value else {
            panic!("expected mesh")
        };
        mesh.validate().unwrap();
        assert!(mesh.corner_vertex_indices.len() < 6);
    }

    #[test]
    fn a_bridge_rejects_the_wrong_artifact_kind() {
        let raster = RasterLayer {
            crs:       Crs::Unknown,
            width:     1,
            height:    1,
            transform: GridTransform {
                origin:     DVec2::ZERO,
                pixel_size: DVec2::ONE,
                rotation:   DVec2::ZERO,
            },
            bands:     Vec::new(),
        };
        assert!(
            GeoPoints
                .execute(&inputs(GeoDataset::Raster(raster)))
                .is_err()
        );
    }

    #[test]
    fn geo_property_uses_the_selected_types_default_for_missing_values() {
        let dataset = GeoDataset::Vector(VectorDataset {
            crs:      Crs::Unknown,
            features: vec![GeoFeature {
                id:         9,
                geometry:   None,
                properties: BTreeMap::new(),
            }],
        });
        let geometry = GeometryValue::Points(GeometryPoints {
            attributes: point_attributes(vec![Vec3::ZERO], vec![9]),
        });
        let mut inputs = inputs(dataset);
        inputs.insert(
            "geometry".into(),
            RuntimeValue::Cpu(PlainValue::Raw(geometry.to_raw_value().unwrap())),
        );
        let outputs = GeoProperty {
            name: "missing".into(),
            kind: GeoPropertyKind::I64,
        }
        .execute(&inputs)
        .unwrap();
        let RuntimeValue::Cpu(PlainValue::Array(values)) = &outputs["value"] else {
            panic!("GeoProperty did not return a plain-value array")
        };
        assert_eq!(values, &[PlainValue::Int64(0)]);
    }
}
