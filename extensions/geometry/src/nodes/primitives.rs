use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use super::value::output;
use crate::{
    AttributeDomain, AttributeValues, GeometryAttributes, GeometryMesh, GeometryTypeSystem,
    GeometryValue, POSITION_ATTRIBUTE, PortType, Type,
};

const MAX_AXIS_SEGMENTS: u32 = 4_096;
const MAX_GENERATED_POINTS: u64 = 1_000_000;

fn ports() -> Ports {
    [(
        "mesh".into(),
        PortDescriptor::output(PortType::exact(Type::Mesh)),
    )]
    .into()
}

fn mesh(positions: Vec<Vec3>, faces: impl IntoIterator<Item = Vec<u32>>) -> GeometryMesh {
    let mut face_offsets = vec![0];
    let mut corner_vertex_indices = Vec::new();
    for face in faces {
        corner_vertex_indices.extend(face);
        face_offsets.push(corner_vertex_indices.len() as u32);
    }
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

fn generated(mesh: GeometryMesh) -> Result<PortValues, ExecutionError> {
    mesh.validate()
        .map_err(|errors| ExecutionError::NodeFailed {
            message: format!("generated invalid mesh: {errors:?}"),
        })?;
    output("mesh", GeometryValue::Mesh(mesh))
}

fn positive(name: &str, value: f32) -> Result<(), ExecutionError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(ExecutionError::NodeFailed {
            message: format!("{name} must be finite and greater than zero"),
        })
    }
}

fn segments(name: &str, value: u32, minimum: u32) -> Result<(), ExecutionError> {
    if (minimum..=MAX_AXIS_SEGMENTS).contains(&value) {
        Ok(())
    } else {
        Err(ExecutionError::NodeFailed {
            message: format!("{name} must be between {minimum} and {MAX_AXIS_SEGMENTS}"),
        })
    }
}

macro_rules! primitive_spec {
    ($name:ident) => {
        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

            fn category(&self) -> Option<SmolStr> { Some("Primitive".into()) }

            fn ports(&self) -> Ports { ports() }

            fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Cube {
    /// Full dimensions on each axis.
    pub size: Vec3,
}
impl Default for Cube {
    fn default() -> Self { Self { size: Vec3::ONE } }
}
primitive_spec!(Cube);
impl CpuExecute for Cube {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        if !self.size.is_finite() || self.size.min_element() <= 0.0 {
            return Err(ExecutionError::NodeFailed {
                message: "cube size must be finite and positive on every axis".into(),
            });
        }
        let h = self.size * 0.5;
        generated(mesh(
            vec![
                Vec3::new(-h.x, -h.y, -h.z),
                Vec3::new(h.x, -h.y, -h.z),
                Vec3::new(h.x, h.y, -h.z),
                Vec3::new(-h.x, h.y, -h.z),
                Vec3::new(-h.x, -h.y, h.z),
                Vec3::new(h.x, -h.y, h.z),
                Vec3::new(h.x, h.y, h.z),
                Vec3::new(-h.x, h.y, h.z),
            ],
            [
                vec![0, 3, 2, 1],
                vec![4, 5, 6, 7],
                vec![0, 1, 5, 4],
                vec![1, 2, 6, 5],
                vec![2, 3, 7, 6],
                vec![3, 0, 4, 7],
            ],
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Plane {
    pub size: Vec2,
}
impl Default for Plane {
    fn default() -> Self { Self { size: Vec2::ONE } }
}
primitive_spec!(Plane);
impl CpuExecute for Plane {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        if !self.size.is_finite() || self.size.min_element() <= 0.0 {
            return Err(ExecutionError::NodeFailed {
                message: "plane size must be finite and positive on both axes".into(),
            });
        }
        let h = self.size * 0.5;
        generated(mesh(
            vec![
                Vec3::new(-h.x, -h.y, 0.0),
                Vec3::new(h.x, -h.y, 0.0),
                Vec3::new(h.x, h.y, 0.0),
                Vec3::new(-h.x, h.y, 0.0),
            ],
            [vec![0, 1, 2, 3]],
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Grid {
    pub size:    Vec2,
    pub columns: u32,
    pub rows:    u32,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            size:    Vec2::ONE,
            columns: 1,
            rows:    1,
        }
    }
}
primitive_spec!(Grid);
impl CpuExecute for Grid {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        if !self.size.is_finite() || self.size.min_element() <= 0.0 {
            return Err(ExecutionError::NodeFailed {
                message: "grid size must be finite and positive on both axes".into(),
            });
        }
        segments("columns", self.columns, 1)?;
        segments("rows", self.rows, 1)?;
        if (self.columns as u64 + 1) * (self.rows as u64 + 1) > MAX_GENERATED_POINTS {
            return Err(ExecutionError::NodeFailed {
                message: format!("grid exceeds the {MAX_GENERATED_POINTS} point safety limit"),
            });
        }
        let stride = self.columns + 1;
        let mut positions = Vec::with_capacity(((self.columns + 1) * (self.rows + 1)) as usize);
        for row in 0..=self.rows {
            for column in 0..=self.columns {
                positions.push(Vec3::new(
                    (column as f32 / self.columns as f32 - 0.5) * self.size.x,
                    (row as f32 / self.rows as f32 - 0.5) * self.size.y,
                    0.0,
                ));
            }
        }
        let faces = (0..self.rows).flat_map(|row| {
            (0..self.columns).map(move |column| {
                let a = row * stride + column;
                vec![a, a + 1, a + stride + 1, a + stride]
            })
        });
        generated(mesh(positions, faces))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Circle {
    pub radius:   f32,
    pub vertices: u32,
}
impl Default for Circle {
    fn default() -> Self {
        Self {
            radius:   1.0,
            vertices: 32,
        }
    }
}
primitive_spec!(Circle);
impl CpuExecute for Circle {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        positive("radius", self.radius)?;
        segments("vertices", self.vertices, 3)?;
        let positions = (0..self.vertices)
            .map(|i| {
                let angle = TAU * i as f32 / self.vertices as f32;
                Vec3::new(angle.cos() * self.radius, angle.sin() * self.radius, 0.0)
            })
            .collect();
        generated(mesh(positions, [(0..self.vertices).collect()]))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Cylinder {
    pub radius:   f32,
    pub depth:    f32,
    pub vertices: u32,
}
impl Default for Cylinder {
    fn default() -> Self {
        Self {
            radius:   1.0,
            depth:    2.0,
            vertices: 32,
        }
    }
}
primitive_spec!(Cylinder);
impl CpuExecute for Cylinder {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        positive("radius", self.radius)?;
        positive("depth", self.depth)?;
        segments("vertices", self.vertices, 3)?;
        let mut positions = Vec::with_capacity(self.vertices as usize * 2);
        for z in [-self.depth * 0.5, self.depth * 0.5] {
            positions.extend((0..self.vertices).map(|i| {
                let angle = TAU * i as f32 / self.vertices as f32;
                Vec3::new(angle.cos() * self.radius, angle.sin() * self.radius, z)
            }));
        }
        let mut faces = Vec::with_capacity(self.vertices as usize + 2);
        faces.push((0..self.vertices).rev().collect());
        faces.push((self.vertices..self.vertices * 2).collect());
        faces.extend((0..self.vertices).map(|i| {
            let next = (i + 1) % self.vertices;
            vec![i, next, self.vertices + next, self.vertices + i]
        }));
        generated(mesh(positions, faces))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Cone {
    pub radius:   f32,
    pub depth:    f32,
    pub vertices: u32,
}
impl Default for Cone {
    fn default() -> Self {
        Self {
            radius:   1.0,
            depth:    2.0,
            vertices: 32,
        }
    }
}
primitive_spec!(Cone);
impl CpuExecute for Cone {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        positive("radius", self.radius)?;
        positive("depth", self.depth)?;
        segments("vertices", self.vertices, 3)?;
        let mut positions: Vec<_> = (0..self.vertices)
            .map(|i| {
                let angle = TAU * i as f32 / self.vertices as f32;
                Vec3::new(
                    angle.cos() * self.radius,
                    angle.sin() * self.radius,
                    -self.depth * 0.5,
                )
            })
            .collect();
        positions.push(Vec3::new(0.0, 0.0, self.depth * 0.5));
        let apex = self.vertices;
        let mut faces = vec![(0..self.vertices).rev().collect()];
        faces.extend((0..self.vertices).map(|i| vec![i, (i + 1) % self.vertices, apex]));
        generated(mesh(positions, faces))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Sphere {
    pub radius:   f32,
    pub segments: u32,
    pub rings:    u32,
}
impl Default for Sphere {
    fn default() -> Self {
        Self {
            radius:   1.0,
            segments: 32,
            rings:    16,
        }
    }
}
primitive_spec!(Sphere);
impl CpuExecute for Sphere {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        positive("radius", self.radius)?;
        segments("segments", self.segments, 3)?;
        segments("rings", self.rings, 2)?;
        if self.segments as u64 * (self.rings as u64 - 1) + 2 > MAX_GENERATED_POINTS {
            return Err(ExecutionError::NodeFailed {
                message: format!("sphere exceeds the {MAX_GENERATED_POINTS} point safety limit"),
            });
        }
        let mut positions = vec![Vec3::Z * self.radius];
        for ring in 1..self.rings {
            let polar = PI * ring as f32 / self.rings as f32;
            for segment in 0..self.segments {
                let azimuth = TAU * segment as f32 / self.segments as f32;
                positions.push(
                    Vec3::new(
                        polar.sin() * azimuth.cos(),
                        polar.sin() * azimuth.sin(),
                        polar.cos(),
                    ) * self.radius,
                );
            }
        }
        let bottom = positions.len() as u32;
        positions.push(-Vec3::Z * self.radius);
        let mut faces = Vec::new();
        for segment in 0..self.segments {
            let next = (segment + 1) % self.segments;
            faces.push(vec![0, 1 + segment, 1 + next]);
        }
        for ring in 0..self.rings - 2 {
            let start = 1 + ring * self.segments;
            let next_ring = start + self.segments;
            for segment in 0..self.segments {
                let next = (segment + 1) % self.segments;
                faces.push(vec![
                    start + segment,
                    next_ring + segment,
                    next_ring + next,
                    start + next,
                ]);
            }
        }
        let last_ring = 1 + (self.rings - 2) * self.segments;
        for segment in 0..self.segments {
            let next = (segment + 1) % self.segments;
            faces.push(vec![last_ring + segment, bottom, last_ring + next]);
        }
        generated(mesh(positions, faces))
    }
}

pub struct PrimitiveNodesPlugin;
impl Plugin for PrimitiveNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Cube>()
            .register_type::<Sphere>()
            .register_type::<Plane>()
            .register_type::<Cylinder>()
            .register_type::<Cone>()
            .register_type::<Circle>()
            .register_type::<Grid>();
    }
}

#[cfg(test)]
mod tests {
    use snd_exec::{PlainValue, RuntimeValue};

    use super::*;

    fn generated_mesh(node: &impl CpuExecute) -> GeometryMesh {
        let outputs = node.execute(&PortValues::new()).unwrap();
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["mesh"] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Mesh(mesh) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected mesh")
        };
        mesh
    }

    #[test]
    fn primitive_topology_is_valid() {
        for mesh in [
            generated_mesh(&Cube::default()),
            generated_mesh(&Sphere::default()),
            generated_mesh(&Plane::default()),
            generated_mesh(&Cylinder::default()),
            generated_mesh(&Cone::default()),
            generated_mesh(&Circle::default()),
            generated_mesh(&Grid::default()),
        ] {
            assert_eq!(mesh.validate(), Ok(()));
        }
    }

    #[test]
    fn grid_counts_points_and_faces_from_subdivisions() {
        let mesh = generated_mesh(&Grid {
            size:    Vec2::ONE,
            columns: 3,
            rows:    2,
        });
        assert_eq!(mesh.face_offsets.len() - 1, 6);
        let Some(AttributeValues::Vec3F32(points)) = mesh
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
        else {
            panic!("position missing")
        };
        assert_eq!(points.len(), 12);
    }

    #[test]
    fn invalid_configuration_is_reported() {
        assert!(
            Circle {
                radius:   1.0,
                vertices: 2,
            }
            .execute(&PortValues::new())
            .is_err()
        );
        assert!(
            Cube {
                size: Vec3::new(1.0, 0.0, 1.0),
            }
            .execute(&PortValues::new())
            .is_err()
        );
    }
}
