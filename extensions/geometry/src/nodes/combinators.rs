//! Merges and repeats geometry: `JoinGeometry`, `Duplicate`.

use std::collections::BTreeMap;

use bevy::{
    math::{DVec2, DVec3, DVec4},
    prelude::*,
};
use manifold_rust::{
    manifold::Manifold,
    types::{Error as ManifoldError, MeshGL64},
};
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use super::value::{expect_mesh, input, validated_output};
use crate::{
    AttributeDomain, AttributeKey, AttributeValues, GeometryMesh, GeometryTypeSystem,
    GeometryValue, POSITION_ATTRIBUTE, PortType, Type, algorithms,
};

const MAX_JOIN_INPUTS: u8 = 32;
const MAX_DUPLICATE_COUNT: u32 = 10_000;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum BooleanOperation {
    #[default]
    Union,
    Difference,
    Intersect,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Boolean {
    pub operation: BooleanOperation,
}

impl NodeSpec for Boolean {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Combinator".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "a".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "b".into(),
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

#[derive(Clone)]
struct Property {
    key:   AttributeKey,
    ty:    Type,
    lanes: usize,
}

fn property_lanes(values: &AttributeValues) -> Option<usize> {
    Some(match values {
        AttributeValues::F32(_) | AttributeValues::F64(_) => 1,
        AttributeValues::Vec2F32(_) | AttributeValues::Vec2F64(_) => 2,
        AttributeValues::Vec3F32(_) | AttributeValues::Vec3F64(_) => 3,
        AttributeValues::Vec4F32(_) | AttributeValues::Vec4F64(_) => 4,
        AttributeValues::Mat3F32(_) => 9,
        AttributeValues::Mat4F32(_) => 16,
        _ => return None,
    })
}

fn property_schema(a: &GeometryMesh, b: &GeometryMesh) -> Vec<Property> {
    let mut found: BTreeMap<AttributeKey, (Type, usize, bool)> = BTreeMap::new();
    for mesh in [a, b] {
        for (key, values) in mesh.attributes.iter() {
            if key.domain != AttributeDomain::Point || key.name == POSITION_ATTRIBUTE {
                continue;
            }
            let Some(lanes) = property_lanes(values) else {
                continue;
            };
            found
                .entry(key.clone())
                .and_modify(|entry| entry.2 |= entry.0 != values.ty())
                .or_insert((values.ty(), lanes, false));
        }
    }
    found
        .into_iter()
        .filter(|(_, (_, _, conflict))| !conflict)
        .map(|(key, (ty, lanes, _))| Property { key, ty, lanes })
        .collect()
}

fn push_property(out: &mut Vec<f64>, values: Option<&AttributeValues>, index: usize, lanes: usize) {
    match values {
        Some(AttributeValues::F32(v)) => out.push(v[index] as f64),
        Some(AttributeValues::F64(v)) => out.push(v[index]),
        Some(AttributeValues::Vec2F32(v)) => out.extend(v[index].to_array().map(f64::from)),
        Some(AttributeValues::Vec3F32(v)) => out.extend(v[index].to_array().map(f64::from)),
        Some(AttributeValues::Vec4F32(v)) => out.extend(v[index].to_array().map(f64::from)),
        Some(AttributeValues::Vec2F64(v)) => out.extend(v[index].to_array()),
        Some(AttributeValues::Vec3F64(v)) => out.extend(v[index].to_array()),
        Some(AttributeValues::Vec4F64(v)) => out.extend(v[index].to_array()),
        Some(AttributeValues::Mat3F32(v)) => out.extend(v[index].to_cols_array().map(f64::from)),
        Some(AttributeValues::Mat4F32(v)) => out.extend(v[index].to_cols_array().map(f64::from)),
        _ => out.extend(std::iter::repeat_n(0.0, lanes)),
    }
}

fn to_manifold(mesh: &GeometryMesh, schema: &[Property]) -> Result<Manifold, ExecutionError> {
    let positions = algorithms::mesh_positions(mesh).ok_or_else(|| ExecutionError::NodeFailed {
        message: "mesh has no position attribute".into(),
    })?;
    let stride = 3 + schema.iter().map(|p| p.lanes).sum::<usize>();
    let mut vert_properties = Vec::with_capacity(positions.len() * stride);
    for (index, position) in positions.iter().enumerate() {
        vert_properties.extend(position.to_array().map(f64::from));
        for property in schema {
            push_property(
                &mut vert_properties,
                mesh.attributes.get(&property.key.name, property.key.domain),
                index,
                property.lanes,
            );
        }
    }
    let tri_verts = algorithms::mesh_faces(mesh)
        .flat_map(|face| {
            (1..face.len().saturating_sub(1))
                .flat_map(move |i| [face[0] as u64, face[i] as u64, face[i + 1] as u64])
        })
        .collect();
    let manifold = Manifold::from_mesh_gl64(&MeshGL64 {
        num_prop: stride as u64,
        vert_properties,
        tri_verts,
        ..Default::default()
    });
    if manifold.status() != ManifoldError::NoError {
        return Err(ExecutionError::NodeFailed {
            message: format!(
                "Manifold rejected Boolean input: {}",
                manifold.status().to_str()
            ),
        });
    }
    Ok(manifold)
}

fn decode_property(ty: Type, rows: &[&[f64]]) -> AttributeValues {
    match ty {
        Type::F32 => AttributeValues::F32(rows.iter().map(|r| r[0] as f32).collect()),
        Type::F64 => AttributeValues::F64(rows.iter().map(|r| r[0]).collect()),
        Type::Vec2F32 => AttributeValues::Vec2F32(
            rows.iter()
                .map(|r| Vec2::new(r[0] as f32, r[1] as f32))
                .collect(),
        ),
        Type::Vec3F32 => AttributeValues::Vec3F32(
            rows.iter()
                .map(|r| Vec3::new(r[0] as f32, r[1] as f32, r[2] as f32))
                .collect(),
        ),
        Type::Vec4F32 => AttributeValues::Vec4F32(
            rows.iter()
                .map(|r| Vec4::new(r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32))
                .collect(),
        ),
        Type::Vec2F64 => {
            AttributeValues::Vec2F64(rows.iter().map(|r| DVec2::new(r[0], r[1])).collect())
        },
        Type::Vec3F64 => {
            AttributeValues::Vec3F64(rows.iter().map(|r| DVec3::new(r[0], r[1], r[2])).collect())
        },
        Type::Vec4F64 => AttributeValues::Vec4F64(
            rows.iter()
                .map(|r| DVec4::new(r[0], r[1], r[2], r[3]))
                .collect(),
        ),
        Type::Mat3F32 => AttributeValues::Mat3F32(
            rows.iter()
                .map(|r| Mat3::from_cols_array(&std::array::from_fn(|i| r[i] as f32)))
                .collect(),
        ),
        Type::Mat4F32 => AttributeValues::Mat4F32(
            rows.iter()
                .map(|r| Mat4::from_cols_array(&std::array::from_fn(|i| r[i] as f32)))
                .collect(),
        ),
        _ => unreachable!(),
    }
}

impl CpuExecute for Boolean {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let left = expect_mesh(input(inputs, "a")?)?;
        let right = expect_mesh(input(inputs, "b")?)?;
        let schema = property_schema(&left, &right);
        let left = to_manifold(&left, &schema)?;
        let right = to_manifold(&right, &schema)?;
        let result = match self.operation {
            BooleanOperation::Union => left.union(&right),
            BooleanOperation::Difference => left.difference(&right),
            BooleanOperation::Intersect => left.intersection(&right),
        };
        if result.status() != ManifoldError::NoError {
            return Err(ExecutionError::NodeFailed {
                message: format!("Manifold Boolean failed: {}", result.status().to_str()),
            });
        }
        let raw = result.get_mesh_gl64(-1);
        let stride = raw.num_prop as usize;
        let rows: Vec<&[f64]> = if stride == 0 {
            Vec::new()
        } else {
            raw.vert_properties.chunks_exact(stride).collect()
        };
        let mut attributes = crate::GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(
                rows.iter()
                    .map(|r| Vec3::new(r[0] as f32, r[1] as f32, r[2] as f32))
                    .collect(),
            ),
        );
        let mut offset = 3;
        for property in schema {
            let slices: Vec<&[f64]> = rows
                .iter()
                .map(|row| &row[offset..offset + property.lanes])
                .collect();
            attributes.insert(
                property.key.name,
                AttributeDomain::Point,
                decode_property(property.ty, &slices),
            );
            offset += property.lanes;
        }
        let corners: Vec<u32> = raw.tri_verts.into_iter().map(|v| v as u32).collect();
        let face_offsets = (0..=corners.len() / 3).map(|i| (i * 3) as u32).collect();
        validated_output(
            "output",
            GeometryValue::Mesh(GeometryMesh {
                face_offsets,
                corner_vertex_indices: corners,
                attributes,
            }),
        )
    }
}

/// v1 scoped to Mesh-only (see `design/geometry/GeometryNodes.md`'s Combinators section, which
/// doesn't fix a type - Mesh is by far the common case for a graph-typed port system).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct JoinGeometry {
    pub input_count: u8,
}
impl Default for JoinGeometry {
    fn default() -> Self { Self { input_count: 2 } }
}
impl NodeSpec for JoinGeometry {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Combinator".into()) }

    fn ports(&self) -> Ports {
        (0..self.input_count.clamp(1, MAX_JOIN_INPUTS))
            .map(|n| {
                (
                    format!("mesh_{n}").into(),
                    PortDescriptor::input(PortType::exact(Type::Mesh)),
                )
            })
            .chain(std::iter::once((
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Mesh)),
            )))
            .collect()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for JoinGeometry {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let meshes: Vec<GeometryMesh> = (0..self.input_count.clamp(1, MAX_JOIN_INPUTS))
            .map(|n| expect_mesh(input(inputs, &format!("mesh_{n}"))?))
            .collect::<Result<_, _>>()?;
        let merged = algorithms::merge_meshes(&meshes);
        validated_output("output", GeometryValue::Mesh(merged))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Duplicate {
    pub count:  u32,
    pub offset: Vec3,
}
impl Default for Duplicate {
    fn default() -> Self {
        Self {
            count:  2,
            offset: Vec3::X,
        }
    }
}
impl NodeSpec for Duplicate {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Combinator".into()) }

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
impl CpuExecute for Duplicate {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if self.count == 0 || self.count > MAX_DUPLICATE_COUNT {
            return Err(ExecutionError::NodeFailed {
                message: format!("count must be between 1 and {MAX_DUPLICATE_COUNT}"),
            });
        }
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let copies: Vec<GeometryMesh> = (0..self.count)
            .map(|i| {
                let mut copy = mesh.clone();
                if let Some(AttributeValues::Vec3F32(positions)) = copy.attributes.0.get_mut(
                    &AttributeKey::new(POSITION_ATTRIBUTE, AttributeDomain::Point),
                ) {
                    for position in positions.iter_mut() {
                        *position += self.offset * i as f32;
                    }
                }
                copy
            })
            .collect();
        let merged = algorithms::merge_meshes(&copies);
        validated_output("output", GeometryValue::Mesh(merged))
    }
}

pub struct CombinatorNodesPlugin;
impl Plugin for CombinatorNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<BooleanOperation>()
            .register_type::<Boolean>()
            .register_type::<JoinGeometry>()
            .register_type::<Duplicate>();
    }
}

#[cfg(test)]
mod tests {
    use snd_exec::{PlainValue, RuntimeValue};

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

    fn output_mesh(outputs: &PortValues) -> GeometryMesh {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["output"] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Mesh(mesh) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected mesh")
        };
        mesh
    }

    fn boolean_inputs(a: GeometryMesh, b: GeometryMesh) -> PortValues {
        [
            (
                "a".into(),
                RuntimeValue::Cpu(PlainValue::Raw(
                    GeometryValue::Mesh(a).to_raw_value().unwrap(),
                )),
            ),
            (
                "b".into(),
                RuntimeValue::Cpu(PlainValue::Raw(
                    GeometryValue::Mesh(b).to_raw_value().unwrap(),
                )),
            ),
        ]
        .into()
    }

    #[test]
    fn boolean_operations_produce_valid_manifold_meshes() {
        let a = cube_mesh();
        let mut b = cube_mesh();
        if let Some(AttributeValues::Vec3F32(positions)) = b.attributes.0.get_mut(
            &AttributeKey::new(POSITION_ATTRIBUTE, AttributeDomain::Point),
        ) {
            for position in positions {
                position.x += 0.5;
            }
        }
        for operation in [
            BooleanOperation::Union,
            BooleanOperation::Difference,
            BooleanOperation::Intersect,
        ] {
            let result = output_mesh(
                &Boolean { operation }
                    .execute(&boolean_inputs(a.clone(), b.clone()))
                    .unwrap(),
            );
            assert_eq!(result.validate(), Ok(()));
        }
    }

    #[test]
    fn join_geometry_concatenates_two_cubes() {
        let a = cube_mesh();
        let b = cube_mesh();
        let raw_a = GeometryValue::Mesh(a).to_raw_value().unwrap();
        let raw_b = GeometryValue::Mesh(b).to_raw_value().unwrap();
        let inputs: PortValues = [
            ("mesh_0".into(), RuntimeValue::Cpu(PlainValue::Raw(raw_a))),
            ("mesh_1".into(), RuntimeValue::Cpu(PlainValue::Raw(raw_b))),
        ]
        .into();
        let result = output_mesh(&JoinGeometry { input_count: 2 }.execute(&inputs).unwrap());
        assert_eq!(result.face_offsets.len() - 1, 12);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn duplicate_merges_n_offset_copies() {
        let mesh = cube_mesh();
        let raw = GeometryValue::Mesh(mesh).to_raw_value().unwrap();
        let inputs: PortValues = [("input".into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into();
        let result = output_mesh(
            &Duplicate {
                count:  3,
                offset: Vec3::X,
            }
            .execute(&inputs)
            .unwrap(),
        );
        assert_eq!(result.face_offsets.len() - 1, 18);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn duplicate_rejects_zero_count() {
        let mesh = cube_mesh();
        let raw = GeometryValue::Mesh(mesh).to_raw_value().unwrap();
        let inputs: PortValues = [("input".into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into();
        assert!(
            Duplicate {
                count:  0,
                offset: Vec3::X,
            }
            .execute(&inputs)
            .is_err()
        );
    }
}
