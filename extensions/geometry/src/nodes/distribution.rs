//! Mesh <-> Points distribution workflows: `ScatterPoints`, `InstanceOnPoints`,
//! `PointsToVertices`.

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use super::value::{expect_mesh, expect_points, input, validated_output};
use crate::{
    AttributeDomain, AttributeKey, AttributeValues, GeometryAttributes, GeometryMesh,
    GeometryPoints, GeometryTypeSystem, GeometryValue, POSITION_ATTRIBUTE, PortType, Type,
    algorithms,
};

const MAX_SCATTER_POINTS: u32 = 1_000_000;
const MAX_INSTANCES: usize = 10_000;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum ScatterFamily {
    #[default]
    Random,
    OnFaces,
}

/// Distributes points across a Mesh's surface: uniformly at random, area-weighted over its
/// triangulated faces (`Random`), or one point per face centroid (`OnFaces`).
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ScatterPoints {
    pub family: ScatterFamily,
    pub count:  u32,
    pub seed:   u64,
}
impl Default for ScatterPoints {
    fn default() -> Self {
        Self {
            family: ScatterFamily::Random,
            count:  100,
            seed:   0,
        }
    }
}
impl NodeSpec for ScatterPoints {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Distribution".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Points)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for ScatterPoints {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let positions = algorithms::mesh_positions(&mesh)
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: "mesh has no position attribute".into(),
            })?
            .to_vec();

        let result_positions = match self.family {
            ScatterFamily::OnFaces => algorithms::mesh_faces(&mesh)
                .map(|face| {
                    let sum: Vec3 = face.iter().map(|&v| positions[v as usize]).sum();
                    sum / face.len() as f32
                })
                .collect(),
            ScatterFamily::Random => {
                if self.count == 0 || self.count > MAX_SCATTER_POINTS {
                    return Err(ExecutionError::NodeFailed {
                        message: format!("count must be between 1 and {MAX_SCATTER_POINTS}"),
                    });
                }
                let mut triangles: Vec<(Vec3, Vec3, Vec3, f32)> = Vec::new();
                let mut total_area = 0.0f32;
                for face in algorithms::mesh_faces(&mesh) {
                    for [ia, ib, ic] in algorithms::fan_triangulate(face) {
                        let (a, b, c) = (
                            positions[ia as usize],
                            positions[ib as usize],
                            positions[ic as usize],
                        );
                        total_area += (b - a).cross(c - a).length() * 0.5;
                        triangles.push((a, b, c, total_area));
                    }
                }
                if total_area <= 0.0 {
                    return Err(ExecutionError::NodeFailed {
                        message: "mesh has no surface area to scatter on".into(),
                    });
                }
                let mut rng = algorithms::DeterministicRng::new(self.seed);
                (0..self.count)
                    .map(|_| {
                        let target = rng.next_f32() * total_area;
                        let &(a, b, c, _) = triangles
                            .iter()
                            .find(|(.., cumulative)| *cumulative >= target)
                            .unwrap_or_else(|| triangles.last().unwrap());
                        let (mut u, mut v) = (rng.next_f32(), rng.next_f32());
                        if u + v > 1.0 {
                            u = 1.0 - u;
                            v = 1.0 - v;
                        }
                        a + (b - a) * u + (c - a) * v
                    })
                    .collect()
            },
        };

        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(result_positions),
        );
        validated_output(
            "output",
            GeometryValue::Points(GeometryPoints { attributes }),
        )
    }
}

/// Places a translated copy of a Mesh at every input Point (v1: translation only, no per-point
/// rotation/scale).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct InstanceOnPoints;
impl NodeSpec for InstanceOnPoints {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Distribution".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "points".into(),
                PortDescriptor::input(PortType::exact(Type::Points)),
            ),
            (
                "instance".into(),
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
impl CpuExecute for InstanceOnPoints {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let points = expect_points(input(inputs, "points")?)?;
        let instance = expect_mesh(input(inputs, "instance")?)?;
        let point_positions = match points
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
        {
            Some(AttributeValues::Vec3F32(values)) => values.clone(),
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: "points has no position attribute".into(),
                });
            },
        };
        if point_positions.len() > MAX_INSTANCES {
            return Err(ExecutionError::NodeFailed {
                message: format!("cannot instance onto more than {MAX_INSTANCES} points"),
            });
        }
        let copies: Vec<GeometryMesh> = point_positions
            .iter()
            .map(|&at| {
                let mut copy = instance.clone();
                if let Some(AttributeValues::Vec3F32(positions)) = copy.attributes.0.get_mut(
                    &AttributeKey::new(POSITION_ATTRIBUTE, AttributeDomain::Point),
                ) {
                    for position in positions.iter_mut() {
                        *position += at;
                    }
                }
                copy
            })
            .collect();
        let merged = algorithms::merge_meshes(&copies);
        validated_output("output", GeometryValue::Mesh(merged))
    }
}

/// Converts a Points primitive to Mesh vertices with no faces - also what satisfies
/// `GeometryTypeSystem::can_convert(Points, Mesh)`'s "needs a node" contract.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct PointsToVertices;
impl NodeSpec for PointsToVertices {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Distribution".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Points)),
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
impl CpuExecute for PointsToVertices {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let points = expect_points(input(inputs, "input")?)?;
        let mesh = GeometryMesh {
            face_offsets:          vec![0],
            corner_vertex_indices: Vec::new(),
            attributes:            points.attributes,
        };
        validated_output("output", GeometryValue::Mesh(mesh))
    }
}

pub struct DistributionNodesPlugin;
impl Plugin for DistributionNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ScatterPoints>()
            .register_type::<InstanceOnPoints>()
            .register_type::<PointsToVertices>();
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

    fn raw_input(name: &str, value: GeometryValue) -> PortValues {
        let raw = value.to_raw_value().unwrap();
        [(name.into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into()
    }

    fn output_points(outputs: &PortValues) -> GeometryPoints {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["output"] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Points(points) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected points")
        };
        points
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
    fn scatter_points_on_faces_produces_one_point_per_face() {
        let inputs = raw_input("input", GeometryValue::Mesh(cube_mesh()));
        let node = ScatterPoints {
            family: ScatterFamily::OnFaces,
            count:  0,
            seed:   0,
        };
        let points = output_points(&node.execute(&inputs).unwrap());
        assert_eq!(points.validate(), Ok(()));
        let Some(AttributeValues::Vec3F32(positions)) = points
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
        else {
            panic!("missing position")
        };
        assert_eq!(positions.len(), 6);
    }

    #[test]
    fn scatter_points_random_is_deterministic_for_a_fixed_seed() {
        let inputs = raw_input("input", GeometryValue::Mesh(cube_mesh()));
        let node = ScatterPoints {
            family: ScatterFamily::Random,
            count:  50,
            seed:   7,
        };
        let a = output_points(&node.execute(&inputs).unwrap());
        let b = output_points(&node.execute(&inputs).unwrap());
        assert_eq!(a, b);
    }

    #[test]
    fn instance_on_points_places_a_copy_at_every_point() {
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(vec![Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0)]),
        );
        let points = GeometryPoints { attributes };
        let mut inputs = raw_input("points", GeometryValue::Points(points));
        inputs.extend(raw_input("instance", GeometryValue::Mesh(cube_mesh())));
        let result = output_mesh(&InstanceOnPoints.execute(&inputs).unwrap());
        assert_eq!(result.face_offsets.len() - 1, 12);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn points_to_vertices_produces_a_faceless_mesh() {
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(vec![Vec3::ZERO, Vec3::ONE]),
        );
        let inputs = raw_input(
            "input",
            GeometryValue::Points(GeometryPoints { attributes }),
        );
        let result = output_mesh(&PointsToVertices.execute(&inputs).unwrap());
        assert!(result.corner_vertex_indices.is_empty());
        assert_eq!(result.validate(), Ok(()));
    }
}
