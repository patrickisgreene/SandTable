//! Mesh -> Mesh modifiers.

use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use super::value::{expect_mesh, input, validated_output};
use crate::{
    AttributeDomain, AttributeKey, AttributeValues, GeometryAttributes, GeometryMesh,
    GeometryTypeSystem, GeometryValue, NORMAL_ATTRIBUTE, POSITION_ATTRIBUTE, PortType, Type,
    algorithms,
};

fn mesh_modifier_ports() -> Ports {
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

macro_rules! modifier_spec {
    ($name:ident) => {
        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

            fn category(&self) -> Option<SmolStr> { Some("Modifier".into()) }

            fn ports(&self) -> Ports { mesh_modifier_ports() }

            fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
        }
    };
}

fn require_mesh_positions(mesh: &GeometryMesh) -> Result<Vec<Vec3>, ExecutionError> {
    algorithms::mesh_positions(mesh)
        .map(<[Vec3]>::to_vec)
        .ok_or_else(|| ExecutionError::NodeFailed {
            message: "mesh has no position attribute".into(),
        })
}

fn position_only_mesh(
    positions: Vec<Vec3>,
    face_offsets: Vec<u32>,
    corner_vertex_indices: Vec<u32>,
) -> GeometryMesh {
    let mut attributes = GeometryAttributes::default();
    attributes.insert(
        POSITION_ATTRIBUTE,
        AttributeDomain::Point,
        AttributeValues::Vec3F32(positions),
    );
    GeometryMesh {
        face_offsets,
        corner_vertex_indices,
        attributes,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Transform {
    pub transform: crate::TransformValue,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            transform: crate::TransformValue::default(),
        }
    }
}
modifier_spec!(Transform);
impl CpuExecute for Transform {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut mesh = expect_mesh(input(inputs, "input")?)?;
        let matrix = Mat4::from_scale_rotation_translation(
            self.transform.scale,
            self.transform.rotation,
            self.transform.translation,
        );
        if let Some(AttributeValues::Vec3F32(positions)) = mesh.attributes.0.get_mut(
            &AttributeKey::new(POSITION_ATTRIBUTE, AttributeDomain::Point),
        ) {
            for position in positions.iter_mut() {
                *position = matrix.transform_point3(*position);
            }
        }
        let normal_rotation = Mat3::from_quat(self.transform.rotation);
        for domain in [AttributeDomain::Point, AttributeDomain::Corner] {
            if let Some(AttributeValues::Vec3F32(normals)) = mesh
                .attributes
                .0
                .get_mut(&AttributeKey::new(NORMAL_ATTRIBUTE, domain))
            {
                for normal in normals.iter_mut() {
                    *normal = (normal_rotation * *normal).normalize_or_zero();
                }
            }
        }
        validated_output("output", GeometryValue::Mesh(mesh))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FlipNormals;
modifier_spec!(FlipNormals);
impl CpuExecute for FlipNormals {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut mesh = expect_mesh(input(inputs, "input")?)?;
        let offsets = mesh.face_offsets.clone();
        for pair in offsets.windows(2) {
            mesh.corner_vertex_indices[pair[0] as usize..pair[1] as usize].reverse();
        }
        for domain in [AttributeDomain::Point, AttributeDomain::Corner] {
            if let Some(AttributeValues::Vec3F32(normals)) = mesh
                .attributes
                .0
                .get_mut(&AttributeKey::new(NORMAL_ATTRIBUTE, domain))
            {
                for normal in normals.iter_mut() {
                    *normal = -*normal;
                }
            }
        }
        validated_output("output", GeometryValue::Mesh(mesh))
    }
}

/// Fan-triangulates every face from its first corner. Assumes roughly convex n-gons (see
/// `algorithms::fan_triangulate`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Triangulate;
modifier_spec!(Triangulate);
impl CpuExecute for Triangulate {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let mut face_offsets = vec![0u32];
        let mut corner_vertex_indices = Vec::new();
        let mut corner_source = Vec::new();
        let mut face_source = Vec::new();
        for (face_index, offsets) in mesh.face_offsets.windows(2).enumerate() {
            let start = offsets[0] as usize;
            let end = offsets[1] as usize;
            let count = end - start;
            for i in 1..count.saturating_sub(1) {
                for rel in [0, i, i + 1] {
                    corner_vertex_indices.push(mesh.corner_vertex_indices[start + rel]);
                    corner_source.push((start + rel) as u32);
                }
                face_offsets.push(corner_vertex_indices.len() as u32);
                face_source.push(face_index as u32);
            }
        }
        let mut attributes = GeometryAttributes::default();
        for (key, values) in mesh.attributes.iter() {
            let remapped = match key.domain {
                AttributeDomain::Point => Some(values.clone()),
                AttributeDomain::Corner => {
                    Some(algorithms::gather_attribute(values, &corner_source))
                },
                AttributeDomain::Face => Some(algorithms::gather_attribute(values, &face_source)),
                AttributeDomain::Edge => None,
            };
            if let Some(values) = remapped {
                attributes.insert(key.name.clone(), key.domain, values);
            }
        }
        let result = GeometryMesh {
            face_offsets,
            corner_vertex_indices,
            attributes,
        };
        validated_output("output", GeometryValue::Mesh(result))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MergeByDistance {
    pub distance: f32,
}
impl Default for MergeByDistance {
    fn default() -> Self { Self { distance: 0.0001 } }
}
modifier_spec!(MergeByDistance);
impl CpuExecute for MergeByDistance {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if !self.distance.is_finite() || self.distance < 0.0 {
            return Err(ExecutionError::NodeFailed {
                message: "distance must be finite and non-negative".into(),
            });
        }
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let positions = require_mesh_positions(&mesh)?;
        let remap = algorithms::weld_positions(&positions, self.distance);

        let mut new_index = vec![u32::MAX; positions.len()];
        let mut point_source = Vec::new();
        for old in 0..positions.len() {
            let representative = remap[old] as usize;
            if new_index[representative] == u32::MAX {
                new_index[representative] = point_source.len() as u32;
                point_source.push(representative as u32);
            }
            new_index[old] = new_index[representative];
        }

        let mut face_offsets = vec![0u32];
        let mut corner_vertex_indices = Vec::new();
        let mut corner_source = Vec::new();
        let mut face_source = Vec::new();
        for (face_index, offsets) in mesh.face_offsets.windows(2).enumerate() {
            let start = offsets[0] as usize;
            let end = offsets[1] as usize;
            let mut kept: Vec<(u32, u32)> = Vec::new();
            for slot in start..end {
                let vertex = new_index[mesh.corner_vertex_indices[slot] as usize];
                if kept.last().map(|(v, _)| *v) != Some(vertex) {
                    kept.push((vertex, slot as u32));
                }
            }
            if kept.len() > 1 && kept.first().map(|(v, _)| *v) == kept.last().map(|(v, _)| *v) {
                kept.pop();
            }
            if kept.len() < 3 {
                continue;
            }
            for (vertex, slot) in kept {
                corner_vertex_indices.push(vertex);
                corner_source.push(slot);
            }
            face_offsets.push(corner_vertex_indices.len() as u32);
            face_source.push(face_index as u32);
        }

        let mut attributes = GeometryAttributes::default();
        for (key, values) in mesh.attributes.iter() {
            let remapped = match key.domain {
                AttributeDomain::Point => Some(algorithms::gather_attribute(values, &point_source)),
                AttributeDomain::Corner => {
                    Some(algorithms::gather_attribute(values, &corner_source))
                },
                AttributeDomain::Face => Some(algorithms::gather_attribute(values, &face_source)),
                AttributeDomain::Edge => None,
            };
            if let Some(values) = remapped {
                attributes.insert(key.name.clone(), key.domain, values);
            }
        }
        let result = GeometryMesh {
            face_offsets,
            corner_vertex_indices,
            attributes,
        };
        validated_output("output", GeometryValue::Mesh(result))
    }
}

/// Adds thickness by duplicating the mesh offset along per-vertex averaged normals and bridging
/// only true open-boundary edges. v1 keeps only the `position` attribute on the result - the
/// shell-doubling and boundary-bridging topology has no well-defined remap for arbitrary named
/// attributes.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Solidify {
    pub thickness: f32,
}
impl Default for Solidify {
    fn default() -> Self { Self { thickness: 0.1 } }
}
modifier_spec!(Solidify);
impl CpuExecute for Solidify {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        algorithms::require_finite("thickness", self.thickness)?;
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let positions = require_mesh_positions(&mesh)?;
        let normals = algorithms::vertex_normals(&mesh, &positions);
        let point_count = positions.len() as u32;

        let mut all_positions = positions.clone();
        all_positions.extend(
            positions
                .iter()
                .zip(&normals)
                .map(|(p, n)| *p - *n * self.thickness),
        );

        let mut face_offsets = vec![0u32];
        let mut corner_vertex_indices = Vec::new();
        for face in algorithms::mesh_faces(&mesh) {
            corner_vertex_indices.extend_from_slice(face);
            face_offsets.push(corner_vertex_indices.len() as u32);
        }
        for face in algorithms::mesh_faces(&mesh) {
            let mut inner: Vec<u32> = face.iter().map(|v| v + point_count).collect();
            inner.reverse();
            corner_vertex_indices.extend(inner);
            face_offsets.push(corner_vertex_indices.len() as u32);
        }
        for (edge, faces) in algorithms::face_adjacency(&mesh) {
            if faces.len() != 1 {
                continue;
            }
            let [a, b] = edge;
            corner_vertex_indices.extend([a, b, b + point_count, a + point_count]);
            face_offsets.push(corner_vertex_indices.len() as u32);
        }

        let result = position_only_mesh(all_positions, face_offsets, corner_vertex_indices);
        validated_output("output", GeometryValue::Mesh(result))
    }
}

/// Extrudes selected faces (an optional Face-domain Bool `selection_attribute`, defaulting to
/// every face) independently along their own normal - Blender's "individual faces" mode, which
/// needs no shared-edge topology surgery. v1 keeps only `position` on the result.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Extrude {
    pub distance:            f32,
    pub selection_attribute: Option<SmolStr>,
}
impl Default for Extrude {
    fn default() -> Self {
        Self {
            distance:            1.0,
            selection_attribute: None,
        }
    }
}
modifier_spec!(Extrude);
impl CpuExecute for Extrude {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        algorithms::require_finite("distance", self.distance)?;
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let positions = require_mesh_positions(&mesh)?;
        let face_count = mesh.face_offsets.len().saturating_sub(1);
        let selection = algorithms::selection_mask(
            &mesh.attributes,
            AttributeDomain::Face,
            self.selection_attribute.as_deref(),
            face_count,
        )?;

        let mut all_positions = positions.clone();
        let mut face_offsets = vec![0u32];
        let mut corner_vertex_indices = Vec::new();

        for (face_index, face) in algorithms::mesh_faces(&mesh).enumerate() {
            if !selection[face_index] {
                corner_vertex_indices.extend_from_slice(face);
                face_offsets.push(corner_vertex_indices.len() as u32);
                continue;
            }
            let normal = algorithms::face_normal(&positions, face);
            let offset = normal * self.distance;
            let new_ids: Vec<u32> = face
                .iter()
                .map(|&v| {
                    let id = all_positions.len() as u32;
                    all_positions.push(positions[v as usize] + offset);
                    id
                })
                .collect();
            corner_vertex_indices.extend(new_ids.iter().copied());
            face_offsets.push(corner_vertex_indices.len() as u32);
            let n = face.len();
            for i in 0..n {
                let a = face[i];
                let b = face[(i + 1) % n];
                let na = new_ids[i];
                let nb = new_ids[(i + 1) % n];
                corner_vertex_indices.extend([a, b, nb, na]);
                face_offsets.push(corner_vertex_indices.len() as u32);
            }
        }

        let result = position_only_mesh(all_positions, face_offsets, corner_vertex_indices);
        validated_output("output", GeometryValue::Mesh(result))
    }
}

struct VertexIncidence {
    corner_slot: usize,
    prev:        u32,
    next:        u32,
}

/// Vertex chamfering on a closed-manifold neighborhood only (an optional Point-domain Bool
/// `selection_attribute`, defaulting to every point). Rejects with a clear error instead of
/// producing broken topology when a selected point's incident faces don't form a closed fan.
/// v1 keeps only `position` on the result.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Bevel {
    pub amount:              f32,
    pub selection_attribute: Option<SmolStr>,
}
impl Default for Bevel {
    fn default() -> Self {
        Self {
            amount:              0.1,
            selection_attribute: None,
        }
    }
}
modifier_spec!(Bevel);
impl CpuExecute for Bevel {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if !(0.0..0.5).contains(&self.amount) {
            return Err(ExecutionError::NodeFailed {
                message: "amount must be between 0 and 0.5".into(),
            });
        }
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let positions = require_mesh_positions(&mesh)?;
        let selection = algorithms::selection_mask(
            &mesh.attributes,
            AttributeDomain::Point,
            self.selection_attribute.as_deref(),
            positions.len(),
        )?;

        let mut incidences: Vec<Vec<VertexIncidence>> =
            (0..positions.len()).map(|_| Vec::new()).collect();
        for offsets in mesh.face_offsets.windows(2) {
            let start = offsets[0] as usize;
            let end = offsets[1] as usize;
            let face = &mesh.corner_vertex_indices[start..end];
            let n = face.len();
            for i in 0..n {
                let v = face[i] as usize;
                if !selection[v] {
                    continue;
                }
                let prev = face[(i + n - 1) % n];
                let next = face[(i + 1) % n];
                incidences[v].push(VertexIncidence {
                    corner_slot: start + i,
                    prev,
                    next,
                });
            }
        }

        let mut all_positions = positions.clone();
        let mut replacement: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        let mut cap_faces: Vec<Vec<u32>> = Vec::new();

        for (v, incs) in incidences.iter().enumerate() {
            if incs.is_empty() {
                continue;
            }
            let mut ordered = vec![0usize];
            let mut used = vec![false; incs.len()];
            used[0] = true;
            for _ in 1..incs.len() {
                let current_next = incs[*ordered.last().unwrap()].next;
                match (0..incs.len()).find(|&i| !used[i] && incs[i].prev == current_next) {
                    Some(i) => {
                        used[i] = true;
                        ordered.push(i);
                    },
                    None => break,
                }
            }
            let closed = ordered.len() == incs.len()
                && incs[ordered[0]].prev == incs[*ordered.last().unwrap()].next;
            if !closed {
                return Err(ExecutionError::NodeFailed {
                    message: format!(
                        "Bevel requires a closed manifold vertex neighborhood; point {v} is open or non-manifold"
                    ),
                });
            }

            let v_pos = positions[v];
            let edge_points: Vec<u32> = ordered
                .iter()
                .map(|&i| {
                    let id = all_positions.len() as u32;
                    all_positions.push(v_pos.lerp(positions[incs[i].next as usize], self.amount));
                    id
                })
                .collect();
            let d = ordered.len();
            for (k, &i) in ordered.iter().enumerate() {
                let prev_point = edge_points[(k + d - 1) % d];
                let next_point = edge_points[k];
                replacement.insert(incs[i].corner_slot, vec![prev_point, next_point]);
            }
            cap_faces.push(edge_points);
        }

        let mut face_offsets = vec![0u32];
        let mut corner_vertex_indices = Vec::new();
        for offsets in mesh.face_offsets.windows(2) {
            let start = offsets[0] as usize;
            let end = offsets[1] as usize;
            for slot in start..end {
                match replacement.get(&slot) {
                    Some(points) => corner_vertex_indices.extend(points.iter().copied()),
                    None => corner_vertex_indices.push(mesh.corner_vertex_indices[slot]),
                }
            }
            face_offsets.push(corner_vertex_indices.len() as u32);
        }
        for cap in cap_faces {
            corner_vertex_indices.extend(cap);
            face_offsets.push(corner_vertex_indices.len() as u32);
        }

        let result = position_only_mesh(all_positions, face_offsets, corner_vertex_indices);
        validated_output("output", GeometryValue::Mesh(result))
    }
}

pub struct ModifierNodesPlugin;
impl Plugin for ModifierNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Transform>()
            .register_type::<FlipNormals>()
            .register_type::<Triangulate>()
            .register_type::<MergeByDistance>()
            .register_type::<Solidify>()
            .register_type::<Extrude>()
            .register_type::<Bevel>();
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
    fn transform_moves_positions() {
        let mesh = cube_mesh();
        let node = Transform {
            transform: crate::TransformValue {
                translation: Vec3::new(1.0, 0.0, 0.0),
                ..Default::default()
            },
        };
        let result = output_mesh(&node.execute(&mesh_input(mesh)).unwrap());
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn flip_normals_reverses_every_face_winding() {
        let mesh = cube_mesh();
        let original_first_face = mesh.corner_vertex_indices[0..4].to_vec();
        let result = output_mesh(&FlipNormals.execute(&mesh_input(mesh)).unwrap());
        let mut reversed = result.corner_vertex_indices[0..4].to_vec();
        reversed.reverse();
        assert_eq!(reversed, original_first_face);
    }

    #[test]
    fn triangulate_converts_every_quad_into_two_triangles() {
        let mesh = cube_mesh();
        let result = output_mesh(&Triangulate.execute(&mesh_input(mesh)).unwrap());
        assert_eq!(result.face_offsets.len() - 1, 12);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn merge_by_distance_is_a_no_op_at_zero_distance() {
        let mesh = cube_mesh();
        let before = mesh.corner_vertex_indices.len();
        let result = output_mesh(
            &MergeByDistance { distance: 0.0 }
                .execute(&mesh_input(mesh))
                .unwrap(),
        );
        assert_eq!(result.corner_vertex_indices.len(), before);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn merge_by_distance_rejects_negative_distance() {
        assert!(
            MergeByDistance { distance: -1.0 }
                .execute(&mesh_input(cube_mesh()))
                .is_err()
        );
    }

    #[test]
    fn solidify_doubles_the_shell_of_a_closed_mesh() {
        let mesh = cube_mesh();
        let result = output_mesh(
            &Solidify { thickness: 0.1 }
                .execute(&mesh_input(mesh))
                .unwrap(),
        );
        assert_eq!(result.face_offsets.len() - 1, 12);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn extrude_every_face_produces_side_walls() {
        let mesh = cube_mesh();
        let result = output_mesh(
            &Extrude {
                distance:            1.0,
                selection_attribute: None,
            }
            .execute(&mesh_input(mesh))
            .unwrap(),
        );
        assert_eq!(result.face_offsets.len() - 1, 6 + 6 * 4);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn bevel_chamfers_every_vertex_of_a_closed_manifold_cube() {
        let mesh = cube_mesh();
        let result = output_mesh(
            &Bevel {
                amount:              0.1,
                selection_attribute: None,
            }
            .execute(&mesh_input(mesh))
            .unwrap(),
        );
        // 6 original quads (now heptagon-ish n-gons with beveled corners) + 8 vertex caps.
        assert_eq!(result.face_offsets.len() - 1, 6 + 8);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn bevel_rejects_out_of_range_amount() {
        assert!(
            Bevel {
                amount:              0.9,
                selection_attribute: None,
            }
            .execute(&mesh_input(cube_mesh()))
            .is_err()
        );
    }
}
