//! Named attribute editing, sampling, removal, and explicit domain conversion.
//!
//! Mutating nodes use [`GeometryKind`] to keep their ports exact while sharing behavior across
//! Points, Curve, and Mesh. Points and Curve expose only the Point domain. Nodes that read one
//! value per element output a type-negotiated `PlainValue::Array`; the compiler accepts the
//! wildcard output against an exact array consumer and execution validates the concrete values.

use std::collections::BTreeMap;

use bevy::{
    math::{DVec2, DVec3, DVec4},
    prelude::*,
};
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use super::value::{expect_mesh, input, plain_output, validated_output, vec3_value};
use crate::{
    AttributeDomain, AttributeKey, AttributeValues, GeometryMesh, GeometryTypeSystem,
    GeometryValue, NORMAL_ATTRIBUTE, POSITION_ATTRIBUTE, PortType, Type, algorithms,
};

fn domain_count(mesh: &GeometryMesh, domain: AttributeDomain) -> usize {
    match domain {
        AttributeDomain::Point => algorithms::mesh_positions(mesh)
            .map(<[Vec3]>::len)
            .unwrap_or(0),
        AttributeDomain::Edge => mesh.edges().len(),
        AttributeDomain::Face => mesh.face_offsets.len().saturating_sub(1),
        AttributeDomain::Corner => mesh.corner_vertex_indices.len(),
    }
}

/// Concrete geometry selected for attribute-node ports.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum GeometryKind {
    Points,
    Curve,
    #[default]
    Mesh,
}

impl GeometryKind {
    fn ty(self) -> Type {
        match self {
            Self::Points => Type::Points,
            Self::Curve => Type::Curve,
            Self::Mesh => Type::Mesh,
        }
    }
}

fn geometry_attributes(value: &GeometryValue) -> &crate::GeometryAttributes {
    match value {
        GeometryValue::Points(v) => &v.attributes,
        GeometryValue::Curve(v) => &v.attributes,
        GeometryValue::Mesh(v) => &v.attributes,
        GeometryValue::Volume(_) => unreachable!("Volumes do not have element attributes"),
    }
}

fn geometry_attributes_mut(value: &mut GeometryValue) -> &mut crate::GeometryAttributes {
    match value {
        GeometryValue::Points(v) => &mut v.attributes,
        GeometryValue::Curve(v) => &mut v.attributes,
        GeometryValue::Mesh(v) => &mut v.attributes,
        GeometryValue::Volume(_) => unreachable!("Volumes do not have element attributes"),
    }
}

fn checked_geometry(
    value: GeometryValue,
    kind: GeometryKind,
    domain: AttributeDomain,
) -> Result<GeometryValue, ExecutionError> {
    let matches = matches!(
        (&value, kind),
        (GeometryValue::Points(_), GeometryKind::Points)
            | (GeometryValue::Curve(_), GeometryKind::Curve)
            | (GeometryValue::Mesh(_), GeometryKind::Mesh)
    );
    if !matches {
        return Err(ExecutionError::NodeFailed {
            message: format!("expected {kind:?} geometry"),
        });
    }
    if kind != GeometryKind::Mesh && domain != AttributeDomain::Point {
        return Err(ExecutionError::NodeFailed {
            message: format!("{kind:?} only supports the Point attribute domain"),
        });
    }
    Ok(value)
}

fn geometry_domain_count(value: &GeometryValue, domain: AttributeDomain) -> usize {
    match value {
        GeometryValue::Points(v) => v
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
            .map_or(0, AttributeValues::len),
        GeometryValue::Curve(v) => v
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
            .map_or(0, AttributeValues::len),
        GeometryValue::Mesh(v) => domain_count(v, domain),
        GeometryValue::Volume(_) => 0,
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum SetPositionMode {
    #[default]
    Offset,
    Set,
}

/// Offsets or overrides position on a Mesh's Point domain, with an optional Point-domain Bool
/// `selection_attribute` (defaulting to every point).
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct SetPosition {
    pub geometry_type:       GeometryKind,
    pub mode:                SetPositionMode,
    pub selection_attribute: Option<SmolStr>,
}
impl Default for SetPosition {
    fn default() -> Self {
        Self {
            geometry_type:       GeometryKind::Mesh,
            mode:                SetPositionMode::Offset,
            selection_attribute: None,
        }
    }
}
impl NodeSpec for SetPosition {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(self.geometry_type.ty())),
            ),
            (
                "value".into(),
                PortDescriptor::input(PortType::exact(Type::Vec3F32)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(self.geometry_type.ty())),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for SetPosition {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut geometry = checked_geometry(
            input(inputs, "input")?,
            self.geometry_type,
            AttributeDomain::Point,
        )?;
        let value = vec3_value(inputs, "value")?;
        let count = geometry_domain_count(&geometry, AttributeDomain::Point);
        let selection = algorithms::selection_mask(
            geometry_attributes(&geometry),
            AttributeDomain::Point,
            self.selection_attribute.as_deref(),
            count,
        )?;
        if let Some(AttributeValues::Vec3F32(positions)) = geometry_attributes_mut(&mut geometry)
            .0
            .get_mut(&AttributeKey::new(
                POSITION_ATTRIBUTE,
                AttributeDomain::Point,
            ))
        {
            for (index, position) in positions.iter_mut().enumerate() {
                if !selection.get(index).copied().unwrap_or(true) {
                    continue;
                }
                *position = match self.mode {
                    SetPositionMode::Offset => *position + value,
                    SetPositionMode::Set => value,
                };
            }
        }
        validated_output("output", geometry)
    }
}

fn plain_value_to_attribute(
    value: &PlainValue,
    ty: Type,
    count: usize,
) -> Result<AttributeValues, ExecutionError> {
    Ok(match (ty, value) {
        (Type::Bool, PlainValue::Bool(v)) => AttributeValues::Bool(vec![*v; count]),
        (Type::String, PlainValue::String(v)) => {
            AttributeValues::String(vec![v.as_str().into(); count])
        },
        (Type::I32, PlainValue::Int(v)) => AttributeValues::I32(vec![*v; count]),
        (Type::U32, PlainValue::Uint(v)) => AttributeValues::U32(vec![*v; count]),
        (Type::I64, PlainValue::Int64(v)) => AttributeValues::I64(vec![*v; count]),
        (Type::U64, PlainValue::Uint64(v)) => AttributeValues::U64(vec![*v; count]),
        (Type::F32, PlainValue::Float(v)) => AttributeValues::F32(vec![*v; count]),
        (Type::F64, PlainValue::Double(v)) => AttributeValues::F64(vec![*v; count]),
        (Type::Vec2F32, PlainValue::Vec2(v)) => AttributeValues::Vec2F32(vec![*v; count]),
        (Type::Vec3F32, PlainValue::Vec3(v)) => AttributeValues::Vec3F32(vec![*v; count]),
        (Type::Vec4F32, PlainValue::Vec4(v)) => AttributeValues::Vec4F32(vec![*v; count]),
        (Type::Vec2I32, PlainValue::IVec2(v)) => AttributeValues::Vec2I32(vec![*v; count]),
        (Type::Vec3I32, PlainValue::IVec3(v)) => AttributeValues::Vec3I32(vec![*v; count]),
        (Type::Vec4I32, PlainValue::IVec4(v)) => AttributeValues::Vec4I32(vec![*v; count]),
        _ => {
            return Err(ExecutionError::NodeFailed {
                message: format!(
                    "value_type {ty} is not supported as a connectable attribute value"
                ),
            });
        },
    })
}

fn attribute_values_to_plain_array(
    values: &AttributeValues,
) -> Result<Vec<PlainValue>, ExecutionError> {
    Ok(match values {
        AttributeValues::Bool(v) => v.iter().copied().map(PlainValue::Bool).collect(),
        AttributeValues::String(v) => v
            .iter()
            .map(|s| PlainValue::String(s.to_string()))
            .collect(),
        AttributeValues::I32(v) => v.iter().copied().map(PlainValue::Int).collect(),
        AttributeValues::U32(v) => v.iter().copied().map(PlainValue::Uint).collect(),
        AttributeValues::I64(v) => v.iter().copied().map(PlainValue::Int64).collect(),
        AttributeValues::U64(v) => v.iter().copied().map(PlainValue::Uint64).collect(),
        AttributeValues::F32(v) => v.iter().copied().map(PlainValue::Float).collect(),
        AttributeValues::F64(v) => v.iter().copied().map(PlainValue::Double).collect(),
        AttributeValues::Vec2F32(v) => v.iter().copied().map(PlainValue::Vec2).collect(),
        AttributeValues::Vec3F32(v) => v.iter().copied().map(PlainValue::Vec3).collect(),
        AttributeValues::Vec4F32(v) => v.iter().copied().map(PlainValue::Vec4).collect(),
        AttributeValues::Vec2I32(v) => v.iter().copied().map(PlainValue::IVec2).collect(),
        AttributeValues::Vec3I32(v) => v.iter().copied().map(PlainValue::IVec3).collect(),
        AttributeValues::Vec4I32(v) => v.iter().copied().map(PlainValue::IVec4).collect(),
        other => {
            return Err(ExecutionError::NodeFailed {
                message: format!(
                    "attribute type {} cannot be read back through a port",
                    other.ty()
                ),
            });
        },
    })
}

/// Writes a named attribute onto a Mesh, targeting one domain. `value_type` drives the `value`
/// port's declared type (the same "ports() reads a property" mechanism `snd_system`'s
/// `MakeArray` uses for its item count).
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct SetAttribute {
    pub geometry_type: GeometryKind,
    pub name:          SmolStr,
    pub domain:        AttributeDomain,
    pub value_type:    Type,
}
impl Default for SetAttribute {
    fn default() -> Self {
        Self {
            geometry_type: GeometryKind::Mesh,
            name:          "value".into(),
            domain:        AttributeDomain::Point,
            value_type:    Type::F32,
        }
    }
}
impl NodeSpec for SetAttribute {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(self.geometry_type.ty())),
            ),
            (
                "value".into(),
                PortDescriptor::input(PortType::exact(self.value_type)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(self.geometry_type.ty())),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for SetAttribute {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut geometry =
            checked_geometry(input(inputs, "input")?, self.geometry_type, self.domain)?;
        let count = geometry_domain_count(&geometry, self.domain);
        let value = snd_exec::input(inputs, "value")?;
        let values = plain_value_to_attribute(value, self.value_type, count)?;
        geometry_attributes_mut(&mut geometry).insert(self.name.clone(), self.domain, values);
        validated_output("output", geometry)
    }
}

/// Reads a named attribute back out on a given domain as an array (one entry per domain
/// element) - see the module doc for why this is an array output rather than a single value.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct SampleAttribute {
    pub geometry_type: GeometryKind,
    pub name:          SmolStr,
    pub domain:        AttributeDomain,
}
impl Default for SampleAttribute {
    fn default() -> Self {
        Self {
            geometry_type: GeometryKind::Mesh,
            name:          "value".into(),
            domain:        AttributeDomain::Point,
        }
    }
}
impl NodeSpec for SampleAttribute {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(self.geometry_type.ty())),
            ),
            (
                "values".into(),
                PortDescriptor::output(PortType::any_array()),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for SampleAttribute {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let geometry = checked_geometry(input(inputs, "input")?, self.geometry_type, self.domain)?;
        let values = geometry_attributes(&geometry)
            .get(&self.name, self.domain)
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: format!("attribute '{}' not found on {:?}", self.name, self.domain),
            })?;
        let array = attribute_values_to_plain_array(values)?;
        Ok(plain_output("values", PlainValue::Array(array)))
    }
}

/// Explicitly moves a named attribute's values from one domain to another - the only way data
/// crosses domains. v1 supports the domain pairs the design doc gives as examples
/// (Corner<->Point, Corner<->Face, Point<->Face); fine-to-coarse conversions average `F32`/
/// `Vec3F32` values and take the first value in the group for every other type, since Rust has no
/// generic numeric average across this crate's ~20 attribute value types.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct DomainConvert {
    pub name: SmolStr,
    pub from: AttributeDomain,
    pub to:   AttributeDomain,
}
impl Default for DomainConvert {
    fn default() -> Self {
        Self {
            name: "value".into(),
            from: AttributeDomain::Corner,
            to:   AttributeDomain::Point,
        }
    }
}
impl NodeSpec for DomainConvert {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Mesh)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}

fn average_or_first(values: &AttributeValues, groups: &[Vec<u32>]) -> AttributeValues {
    match values {
        AttributeValues::Bool(v) => AttributeValues::Bool(
            groups
                .iter()
                .map(|g| g.iter().filter(|&&i| v[i as usize]).count() * 2 >= g.len().max(1))
                .collect(),
        ),
        AttributeValues::F32(v) => AttributeValues::F32(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        0.0
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<f32>() / g.len() as f32
                    }
                })
                .collect(),
        ),
        AttributeValues::Vec3F32(v) => AttributeValues::Vec3F32(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        Vec3::ZERO
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<Vec3>() / g.len() as f32
                    }
                })
                .collect(),
        ),
        AttributeValues::F64(v) => AttributeValues::F64(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        0.0
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<f64>() / g.len() as f64
                    }
                })
                .collect(),
        ),
        AttributeValues::Vec2F32(v) => AttributeValues::Vec2F32(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        Vec2::ZERO
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<Vec2>() / g.len() as f32
                    }
                })
                .collect(),
        ),
        AttributeValues::Vec4F32(v) => AttributeValues::Vec4F32(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        Vec4::ZERO
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<Vec4>() / g.len() as f32
                    }
                })
                .collect(),
        ),
        AttributeValues::Vec2F64(v) => AttributeValues::Vec2F64(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        DVec2::ZERO
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<DVec2>() / g.len() as f64
                    }
                })
                .collect(),
        ),
        AttributeValues::Vec3F64(v) => AttributeValues::Vec3F64(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        DVec3::ZERO
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<DVec3>() / g.len() as f64
                    }
                })
                .collect(),
        ),
        AttributeValues::Vec4F64(v) => AttributeValues::Vec4F64(
            groups
                .iter()
                .map(|g| {
                    if g.is_empty() {
                        DVec4::ZERO
                    } else {
                        g.iter().map(|&i| v[i as usize]).sum::<DVec4>() / g.len() as f64
                    }
                })
                .collect(),
        ),
        _ => {
            let firsts: Vec<u32> = groups
                .iter()
                .map(|g| g.first().copied().unwrap_or(0))
                .collect();
            algorithms::gather_attribute(values, &firsts)
        },
    }
}

fn conversion_groups(
    mesh: &GeometryMesh,
    from: AttributeDomain,
    to: AttributeDomain,
) -> Vec<Vec<u32>> {
    let points = domain_count(mesh, AttributeDomain::Point);
    let faces = domain_count(mesh, AttributeDomain::Face);
    let corners = domain_count(mesh, AttributeDomain::Corner);
    let edges = mesh.edges();
    let edge_ids: BTreeMap<[u32; 2], u32> = edges
        .iter()
        .enumerate()
        .map(|(i, edge)| (*edge, i as u32))
        .collect();
    let mut face_of_corner = vec![0u32; corners];
    let mut edge_of_corner = vec![0u32; corners];
    for (face, offsets) in mesh.face_offsets.windows(2).enumerate() {
        let range = offsets[0] as usize..offsets[1] as usize;
        for corner in range.clone() {
            face_of_corner[corner] = face as u32;
            let next = if corner + 1 == range.end {
                range.start
            } else {
                corner + 1
            };
            let a = mesh.corner_vertex_indices[corner];
            let b = mesh.corner_vertex_indices[next];
            edge_of_corner[corner] = edge_ids[&[a.min(b), a.max(b)]];
        }
    }
    let target_count = match to {
        AttributeDomain::Point => points,
        AttributeDomain::Edge => edges.len(),
        AttributeDomain::Face => faces,
        AttributeDomain::Corner => corners,
    };
    let mut groups = vec![Vec::new(); target_count];
    match (from, to) {
        (AttributeDomain::Point, AttributeDomain::Edge) => {
            for (edge, [a, b]) in edges.iter().enumerate() {
                groups[edge].extend([*a, *b]);
            }
        },
        (AttributeDomain::Point, AttributeDomain::Face) => {
            for (corner, &face) in face_of_corner.iter().enumerate() {
                let point = mesh.corner_vertex_indices[corner];
                if !groups[face as usize].contains(&point) {
                    groups[face as usize].push(point);
                }
            }
        },
        (AttributeDomain::Point, AttributeDomain::Corner) => {
            for (corner, &point) in mesh.corner_vertex_indices.iter().enumerate() {
                groups[corner].push(point);
            }
        },
        (AttributeDomain::Edge, AttributeDomain::Point) => {
            for (edge, [a, b]) in edges.iter().enumerate() {
                groups[*a as usize].push(edge as u32);
                groups[*b as usize].push(edge as u32);
            }
        },
        (AttributeDomain::Edge, AttributeDomain::Face) => {
            for (corner, &face) in face_of_corner.iter().enumerate() {
                let edge = edge_of_corner[corner];
                if !groups[face as usize].contains(&edge) {
                    groups[face as usize].push(edge);
                }
            }
        },
        (AttributeDomain::Edge, AttributeDomain::Corner) => {
            for (corner, &edge) in edge_of_corner.iter().enumerate() {
                groups[corner].push(edge);
            }
        },
        (AttributeDomain::Face, AttributeDomain::Point) => {
            for (corner, &face) in face_of_corner.iter().enumerate() {
                let point = mesh.corner_vertex_indices[corner] as usize;
                if !groups[point].contains(&face) {
                    groups[point].push(face);
                }
            }
        },
        (AttributeDomain::Face, AttributeDomain::Edge) => {
            for (corner, &face) in face_of_corner.iter().enumerate() {
                let edge = edge_of_corner[corner] as usize;
                if !groups[edge].contains(&face) {
                    groups[edge].push(face);
                }
            }
        },
        (AttributeDomain::Face, AttributeDomain::Corner) => {
            for (corner, &face) in face_of_corner.iter().enumerate() {
                groups[corner].push(face);
            }
        },
        (AttributeDomain::Corner, AttributeDomain::Point) => {
            for (corner, &point) in mesh.corner_vertex_indices.iter().enumerate() {
                groups[point as usize].push(corner as u32);
            }
        },
        (AttributeDomain::Corner, AttributeDomain::Edge) => {
            for (corner, &edge) in edge_of_corner.iter().enumerate() {
                groups[edge as usize].push(corner as u32);
            }
        },
        (AttributeDomain::Corner, AttributeDomain::Face) => {
            for (corner, &face) in face_of_corner.iter().enumerate() {
                groups[face as usize].push(corner as u32);
            }
        },
        _ => {},
    }
    groups
}

impl CpuExecute for DomainConvert {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if self.name == POSITION_ATTRIBUTE && self.to != AttributeDomain::Point {
            return Err(ExecutionError::NodeFailed {
                message: "the required 'position' attribute must remain on the Point domain".into(),
            });
        }
        let mut mesh = expect_mesh(input(inputs, "input")?)?;
        let values = mesh
            .attributes
            .get(&self.name, self.from)
            .cloned()
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: format!("attribute '{}' not found on {:?}", self.name, self.from),
            })?;

        let converted = if self.from == self.to {
            values
        } else {
            average_or_first(&values, &conversion_groups(&mesh, self.from, self.to))
        };
        mesh.attributes.remove(&self.name, self.from);
        mesh.attributes
            .insert(self.name.clone(), self.to, converted);
        validated_output("output", GeometryValue::Mesh(mesh))
    }
}

/// Outputs the current per-element normal in context - a Point- or Corner-domain fixed
/// attribute, computed on the fly (per-face normal averaged/broadcast) if not already present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Normal {
    pub domain: AttributeDomain,
}
impl Default for Normal {
    fn default() -> Self {
        Self {
            domain: AttributeDomain::Point,
        }
    }
}
impl NodeSpec for Normal {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "values".into(),
                PortDescriptor::output(PortType::any_array()),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for Normal {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if !matches!(
            self.domain,
            AttributeDomain::Point | AttributeDomain::Corner
        ) {
            return Err(ExecutionError::NodeFailed {
                message: "Normal only supports the Point or Corner domain".into(),
            });
        }
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let normals: Vec<Vec3> = match algorithms::normal_attribute(&mesh, self.domain) {
            Some(existing) => existing.to_vec(),
            None => {
                let positions = algorithms::mesh_positions(&mesh)
                    .ok_or_else(|| ExecutionError::NodeFailed {
                        message: "mesh has no position attribute".into(),
                    })?
                    .to_vec();
                let per_vertex = algorithms::vertex_normals(&mesh, &positions);
                match self.domain {
                    AttributeDomain::Point => per_vertex,
                    _ => mesh
                        .corner_vertex_indices
                        .iter()
                        .map(|&v| per_vertex[v as usize])
                        .collect(),
                }
            },
        };
        let _ = NORMAL_ATTRIBUTE;
        Ok(plain_output(
            "values",
            PlainValue::Array(normals.into_iter().map(PlainValue::Vec3).collect()),
        ))
    }
}

/// Outputs the current element's index/ID for whichever domain the node is evaluated over.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Index {
    pub domain: AttributeDomain,
}
impl NodeSpec for Index {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "values".into(),
                PortDescriptor::output(PortType::any_array()),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for Index {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let count = domain_count(&mesh, self.domain);
        Ok(plain_output(
            "values",
            PlainValue::Array((0..count as u32).map(PlainValue::Uint).collect()),
        ))
    }
}

/// Deletes a named attribute from a domain (a no-op if it doesn't exist).
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct RemoveAttribute {
    pub geometry_type: GeometryKind,
    pub name:          SmolStr,
    pub domain:        AttributeDomain,
}
impl Default for RemoveAttribute {
    fn default() -> Self {
        Self {
            geometry_type: GeometryKind::Mesh,
            name:          "value".into(),
            domain:        AttributeDomain::Point,
        }
    }
}
impl NodeSpec for RemoveAttribute {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Attribute".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(self.geometry_type.ty())),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(self.geometry_type.ty())),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for RemoveAttribute {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if self.name == POSITION_ATTRIBUTE {
            return Err(ExecutionError::NodeFailed {
                message: "the required 'position' attribute cannot be removed".into(),
            });
        }
        let mut geometry =
            checked_geometry(input(inputs, "input")?, self.geometry_type, self.domain)?;
        geometry_attributes_mut(&mut geometry).remove(&self.name, self.domain);
        validated_output("output", geometry)
    }
}

pub struct AttributeNodesPlugin;
impl Plugin for AttributeNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<SetPosition>()
            .register_type::<GeometryKind>()
            .register_type::<SetAttribute>()
            .register_type::<SampleAttribute>()
            .register_type::<DomainConvert>()
            .register_type::<Normal>()
            .register_type::<Index>()
            .register_type::<RemoveAttribute>();
    }
}

#[cfg(test)]
mod tests {
    use snd_exec::RuntimeValue;

    use super::*;
    use crate::nodes::Cube;

    fn cube_mesh() -> GeometryMesh {
        let outputs = Cube::default().execute(&PortValues::new()).unwrap();
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["mesh"] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Mesh(mesh) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected mesh")
        };
        mesh
    }

    fn mesh_input(mesh: GeometryMesh) -> PortValues {
        let raw = GeometryValue::Mesh(mesh).to_raw_value().unwrap();
        [("input".into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into()
    }

    fn output_mesh(outputs: &PortValues) -> GeometryMesh {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["output"] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Mesh(mesh) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected mesh")
        };
        mesh
    }

    #[test]
    fn set_position_offsets_selected_points() {
        let mut inputs = mesh_input(cube_mesh());
        inputs.insert("value".into(), RuntimeValue::Cpu(PlainValue::Vec3(Vec3::X)));
        let result = output_mesh(&SetPosition::default().execute(&inputs).unwrap());
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn set_attribute_then_sample_attribute_round_trips_a_value() {
        let mut inputs = mesh_input(cube_mesh());
        inputs.insert("value".into(), RuntimeValue::Cpu(PlainValue::Float(2.5)));
        let node = SetAttribute {
            name: "weight".into(),
            domain: AttributeDomain::Point,
            value_type: Type::F32,
            ..Default::default()
        };
        let mesh = output_mesh(&node.execute(&inputs).unwrap());
        assert_eq!(mesh.validate(), Ok(()));

        let sampled = SampleAttribute {
            name: "weight".into(),
            domain: AttributeDomain::Point,
            ..Default::default()
        }
        .execute(&mesh_input(mesh))
        .unwrap();
        let RuntimeValue::Cpu(PlainValue::Array(values)) = &sampled["values"] else {
            panic!("expected array")
        };
        assert_eq!(values.len(), 8);
        assert!(matches!(values[0], PlainValue::Float(v) if v == 2.5));
    }

    #[test]
    fn sample_attribute_errors_on_missing_attribute() {
        let inputs = mesh_input(cube_mesh());
        assert!(
            SampleAttribute {
                name: "missing".into(),
                domain: AttributeDomain::Point,
                ..Default::default()
            }
            .execute(&inputs)
            .is_err()
        );
    }

    #[test]
    fn domain_convert_moves_a_value_from_corner_to_point() {
        let mut mesh = cube_mesh();
        let corner_count = mesh.corner_vertex_indices.len();
        mesh.attributes.insert(
            "weight",
            AttributeDomain::Corner,
            AttributeValues::F32(vec![1.0; corner_count]),
        );
        let node = DomainConvert {
            name: "weight".into(),
            from: AttributeDomain::Corner,
            to:   AttributeDomain::Point,
        };
        let result = output_mesh(&node.execute(&mesh_input(mesh)).unwrap());
        assert_eq!(result.validate(), Ok(()));
        assert!(matches!(
            result.attributes.get("weight", AttributeDomain::Point),
            Some(AttributeValues::F32(values)) if values.iter().all(|&v| v == 1.0)
        ));
        assert!(
            result
                .attributes
                .get("weight", AttributeDomain::Corner)
                .is_none()
        );
    }

    #[test]
    fn normal_computes_per_point_normals_when_absent() {
        let outputs = Normal::default().execute(&mesh_input(cube_mesh())).unwrap();
        let RuntimeValue::Cpu(PlainValue::Array(values)) = &outputs["values"] else {
            panic!("expected array")
        };
        assert_eq!(values.len(), 8);
    }

    #[test]
    fn index_outputs_a_sequential_id_per_domain_element() {
        let outputs = Index {
            domain: AttributeDomain::Face,
        }
        .execute(&mesh_input(cube_mesh()))
        .unwrap();
        let RuntimeValue::Cpu(PlainValue::Array(values)) = &outputs["values"] else {
            panic!("expected array")
        };
        assert_eq!(values.len(), 6);
        assert!(matches!(values[5], PlainValue::Uint(5)));
    }

    #[test]
    fn remove_attribute_is_a_no_op_when_missing() {
        let result = output_mesh(
            &RemoveAttribute {
                name: "nonexistent".into(),
                domain: AttributeDomain::Point,
                ..Default::default()
            }
            .execute(&mesh_input(cube_mesh()))
            .unwrap(),
        );
        assert_eq!(result.validate(), Ok(()));
    }
}
