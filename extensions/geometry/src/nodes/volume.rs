//! Dense-SDF Volume primitives, combination, displacement, sampling, resolution, and
//! Mesh <-> Volume conversion.

use std::sync::Arc;

use bevy::{asset::embedded_asset, prelude::*};
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{
    CpuExecute, GpuBufferDispatchSpec, GpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec,
    PortDescriptor, Ports, ReflectCpuExecute, ReflectGpuExecute, ReflectNodeSpec,
};

use super::value::{expect_mesh, expect_volume, input, plain_output, validated_output, vec3_value};
use crate::{GeometryTypeSystem, GeometryValue, GeometryVolume, PortType, Type, algorithms};

const MAX_VOLUME_SAMPLES: u64 = 8_000_000;
/// World-space margin (in voxels) added around a generated primitive so its zero isosurface stays
/// inside the grid - `algorithms::surface_nets` leaves the outermost sample layer open.
const BOUNDARY_PADDING_VOXELS: u32 = 2;

fn volume_output_ports() -> Ports {
    [(
        "volume".into(),
        PortDescriptor::output(PortType::exact(Type::Volume)),
    )]
    .into()
}

fn sample_count(dimensions: UVec3) -> Result<u64, ExecutionError> {
    let count = dimensions.x as u64 * dimensions.y as u64 * dimensions.z as u64;
    if count == 0 || count > MAX_VOLUME_SAMPLES {
        Err(ExecutionError::NodeFailed {
            message: format!("volume must contain between 1 and {MAX_VOLUME_SAMPLES} voxels"),
        })
    } else {
        Ok(count)
    }
}

fn build_volume(
    origin: Vec3,
    voxel_size: f32,
    dimensions: UVec3,
    sdf: impl Fn(Vec3) -> f32,
) -> Result<GeometryVolume, ExecutionError> {
    let count = sample_count(dimensions)? as usize;
    let mut signed_distances = Vec::with_capacity(count);
    for z in 0..dimensions.z {
        for y in 0..dimensions.y {
            for x in 0..dimensions.x {
                let p = origin + Vec3::new(x as f32, y as f32, z as f32) * voxel_size;
                signed_distances.push(sdf(p));
            }
        }
    }
    Ok(GeometryVolume {
        origin,
        voxel_size,
        dimensions,
        signed_distances,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VolumeBox {
    pub size:       Vec3,
    pub voxel_size: f32,
}
impl Default for VolumeBox {
    fn default() -> Self {
        Self {
            size:       Vec3::ONE,
            voxel_size: 0.1,
        }
    }
}
impl NodeSpec for VolumeBox {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports { volume_output_ports() }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for VolumeBox {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        if !self.size.is_finite() || self.size.min_element() <= 0.0 {
            return Err(ExecutionError::NodeFailed {
                message: "size must be finite and positive on every axis".into(),
            });
        }
        algorithms::require_positive("voxel_size", self.voxel_size)?;
        let half = self.size * 0.5;
        let padding = (BOUNDARY_PADDING_VOXELS * 2) as f32 * self.voxel_size;
        let dims = ((self.size + Vec3::splat(padding)) / self.voxel_size)
            .ceil()
            .max(Vec3::ONE);
        let dimensions = UVec3::new(dims.x as u32, dims.y as u32, dims.z as u32);
        let origin = Vec3::new(
            dimensions.x as f32,
            dimensions.y as f32,
            dimensions.z as f32,
        ) * (-0.5 * self.voxel_size);
        let volume = build_volume(origin, self.voxel_size, dimensions, |p| {
            let q = p.abs() - half;
            q.max(Vec3::ZERO).length() + q.x.max(q.y).max(q.z).min(0.0)
        })?;
        validated_output("volume", GeometryValue::Volume(volume))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VolumeSphere {
    pub radius:     f32,
    pub voxel_size: f32,
}
impl Default for VolumeSphere {
    fn default() -> Self {
        Self {
            radius:     1.0,
            voxel_size: 0.1,
        }
    }
}
impl NodeSpec for VolumeSphere {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports { volume_output_ports() }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for VolumeSphere {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        algorithms::require_positive("radius", self.radius)?;
        algorithms::require_positive("voxel_size", self.voxel_size)?;
        let padding = (BOUNDARY_PADDING_VOXELS * 2) as f32 * self.voxel_size;
        let side = ((2.0 * self.radius + padding) / self.voxel_size)
            .ceil()
            .max(1.0) as u32;
        let dimensions = UVec3::splat(side);
        let origin = Vec3::splat(dimensions.x as f32 * -0.5 * self.voxel_size);
        let volume = build_volume(origin, self.voxel_size, dimensions, |p| {
            p.length() - self.radius
        })?;
        validated_output("volume", GeometryValue::Volume(volume))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum VolumeOperation {
    #[default]
    Union,
    Difference,
    Intersect,
}

/// The numerically robust boolean-style workflow (unlike a direct mesh `Boolean`, which is
/// deferred pending a backend choice): elementwise min/max over two matching dense SDF grids.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VolumeCombine {
    pub operation: VolumeOperation,
}
impl NodeSpec for VolumeCombine {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "a".into(),
                PortDescriptor::input(PortType::exact(Type::Volume)),
            ),
            (
                "b".into(),
                PortDescriptor::input(PortType::exact(Type::Volume)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Volume)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for VolumeCombine {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = expect_volume(input(inputs, "a")?)?;
        let b = expect_volume(input(inputs, "b")?)?;
        if a.origin != b.origin || a.voxel_size != b.voxel_size || a.dimensions != b.dimensions {
            return Err(ExecutionError::NodeFailed {
                message:
                    "VolumeCombine requires two volumes sharing origin, voxel_size, and dimensions"
                        .into(),
            });
        }
        let signed_distances = a
            .signed_distances
            .iter()
            .zip(&b.signed_distances)
            .map(|(&x, &y)| match self.operation {
                VolumeOperation::Union => x.min(y),
                VolumeOperation::Difference => x.max(-y),
                VolumeOperation::Intersect => x.max(y),
            })
            .collect();
        let result = GeometryVolume {
            origin: a.origin,
            voxel_size: a.voxel_size,
            dimensions: a.dimensions,
            signed_distances,
        };
        validated_output("output", GeometryValue::Volume(result))
    }
}

/// Offsets a Volume's implicit surface by a uniform scalar (v1 scoping: no noise-field input yet).
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute, GpuExecute)]
pub struct VolumeDisplace {
    pub amount: f32,
}
impl Default for VolumeDisplace {
    fn default() -> Self { Self { amount: 0.0 } }
}
impl NodeSpec for VolumeDisplace {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Volume)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Volume)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Gpu }
}
impl CpuExecute for VolumeDisplace {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        algorithms::require_finite("amount", self.amount)?;
        let mut volume = expect_volume(input(inputs, "input")?)?;
        for value in volume.signed_distances.iter_mut() {
            *value -= self.amount;
        }
        validated_output("output", GeometryValue::Volume(volume))
    }
}
impl GpuExecute for VolumeDisplace {
    fn prepare_buffer(
        &self,
        inputs: &PortValues,
        asset_server: &AssetServer,
    ) -> Result<Option<GpuBufferDispatchSpec>, ExecutionError> {
        algorithms::require_finite("amount", self.amount)?;
        let volume = expect_volume(input(inputs, "input")?)?;
        volume
            .validate()
            .map_err(|errors| ExecutionError::NodeFailed {
                message: format!("VolumeDisplace received an invalid Volume: {errors:?}"),
            })?;
        let input = volume
            .signed_distances
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>();
        let output_size = input.len();
        let sample_count = volume.signed_distances.len();
        let mut parameters = [0; 16];
        parameters[0] = self.amount.to_bits();
        parameters[1] = u32::try_from(sample_count).map_err(|_| ExecutionError::NodeFailed {
            message: "VolumeDisplace sample count exceeds the GPU ABI".into(),
        })?;
        let decode_volume = volume.clone();
        Ok(Some(GpuBufferDispatchSpec {
            shader: asset_server.load("embedded://snd_geometry/nodes/volume_displace.wgsl"),
            input,
            output_size,
            parameters,
            workgroups: UVec3::new((sample_count as u32).div_ceil(64), 1, 1),
            decode: Arc::new(move |bytes| {
                if bytes.len() < output_size {
                    return Err(ExecutionError::NodeFailed {
                        message: format!(
                            "GPU returned {} of {output_size} Volume bytes",
                            bytes.len()
                        ),
                    });
                }
                let mut result = decode_volume.clone();
                result.signed_distances = bytes[..output_size]
                    .chunks_exact(4)
                    .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
                    .collect();
                validated_output("output", GeometryValue::Volume(result))
            }),
        }))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct SampleVolume;
impl NodeSpec for SampleVolume {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "volume".into(),
                PortDescriptor::input(PortType::exact(Type::Volume)),
            ),
            (
                "point".into(),
                PortDescriptor::input(PortType::exact(Type::Vec3F32)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::F32)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for SampleVolume {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let volume = expect_volume(input(inputs, "volume")?)?;
        let point = vec3_value(inputs, "point")?;
        let value = algorithms::sample_volume_trilinear(&volume, point);
        Ok(plain_output("value", PlainValue::Float(value)))
    }
}

/// Resamples a Volume onto a new voxel size, covering the same world-space extent - satisfies
/// both "sets" (the `new_voxel_size` property) and "reads" (the passed-through `voxel_size`
/// output) framing in one node.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VolumeResolution {
    pub new_voxel_size: f32,
}
impl Default for VolumeResolution {
    fn default() -> Self {
        Self {
            new_voxel_size: 0.1,
        }
    }
}
impl NodeSpec for VolumeResolution {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Volume)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Volume)),
            ),
            (
                "voxel_size".into(),
                PortDescriptor::output(PortType::exact(Type::F32)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for VolumeResolution {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        algorithms::require_positive("new_voxel_size", self.new_voxel_size)?;
        let volume = expect_volume(input(inputs, "input")?)?;
        let extent = Vec3::new(
            volume.dimensions.x as f32,
            volume.dimensions.y as f32,
            volume.dimensions.z as f32,
        ) * volume.voxel_size;
        let new_dims = (extent / self.new_voxel_size).ceil().max(Vec3::ONE);
        let dimensions = UVec3::new(new_dims.x as u32, new_dims.y as u32, new_dims.z as u32);
        let resampled = build_volume(volume.origin, self.new_voxel_size, dimensions, |p| {
            algorithms::sample_volume_trilinear(&volume, p)
        })?;
        let mut outputs = validated_output("output", GeometryValue::Volume(resampled))?;
        outputs.extend(plain_output(
            "voxel_size",
            PlainValue::Float(self.new_voxel_size),
        ));
        Ok(outputs)
    }
}

fn closest_point_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

fn ray_triangle_hit(origin: Vec3, dir: Vec3, a: Vec3, b: Vec3, c: Vec3) -> bool {
    const EPS: f32 = 1.0e-7;
    let e1 = b - a;
    let e2 = c - a;
    let h = dir.cross(e2);
    let det = e1.dot(h);
    if det.abs() < EPS {
        return false;
    }
    let f = 1.0 / det;
    let s = origin - a;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(e1);
    let v = f * dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    f * e2.dot(q) > EPS
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum MeshToVolumeFamily {
    #[default]
    Solid,
    Surface,
}

/// v1: brute-force nearest-triangle unsigned distance per voxel (O(voxels x triangles), no
/// spatial acceleration structure - acceptable given the same voxel-count safety cap used
/// elsewhere in this crate), with `Solid`'s sign from even-odd ray-cast parity along +X.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MeshToVolume {
    pub voxel_size: f32,
    pub padding:    f32,
    pub family:     MeshToVolumeFamily,
}
impl Default for MeshToVolume {
    fn default() -> Self {
        Self {
            voxel_size: 0.1,
            padding:    0.2,
            family:     MeshToVolumeFamily::Solid,
        }
    }
}
impl NodeSpec for MeshToVolume {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Volume)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for MeshToVolume {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        algorithms::require_positive("voxel_size", self.voxel_size)?;
        if !self.padding.is_finite() || self.padding < 0.0 {
            return Err(ExecutionError::NodeFailed {
                message: "padding must be finite and non-negative".into(),
            });
        }
        let mesh = expect_mesh(input(inputs, "input")?)?;
        let positions = algorithms::mesh_positions(&mesh)
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: "mesh has no position attribute".into(),
            })?
            .to_vec();
        if positions.is_empty() {
            return Err(ExecutionError::NodeFailed {
                message: "mesh has no points".into(),
            });
        }
        let triangles: Vec<(Vec3, Vec3, Vec3)> = algorithms::mesh_faces(&mesh)
            .flat_map(|face| algorithms::fan_triangulate(face).collect::<Vec<_>>())
            .map(|[a, b, c]| {
                (
                    positions[a as usize],
                    positions[b as usize],
                    positions[c as usize],
                )
            })
            .collect();
        if triangles.is_empty() {
            return Err(ExecutionError::NodeFailed {
                message: "mesh has no faces to voxelize".into(),
            });
        }

        let padding = Vec3::splat(self.padding + BOUNDARY_PADDING_VOXELS as f32 * self.voxel_size);
        let min = positions.iter().copied().reduce(Vec3::min).unwrap() - padding;
        let max = positions.iter().copied().reduce(Vec3::max).unwrap() + padding;
        let extent = (max - min) / self.voxel_size;
        let dimensions = UVec3::new(
            (extent.x.ceil() as u32).max(2),
            (extent.y.ceil() as u32).max(2),
            (extent.z.ceil() as u32).max(2),
        );

        let solid = matches!(self.family, MeshToVolumeFamily::Solid);
        let volume = build_volume(min, self.voxel_size, dimensions, |p| {
            let unsigned = triangles
                .iter()
                .map(|&(a, b, c)| p.distance(closest_point_on_triangle(p, a, b, c)))
                .fold(f32::INFINITY, f32::min);
            if solid
                && triangles
                    .iter()
                    .filter(|&&(a, b, c)| ray_triangle_hit(p, Vec3::X, a, b, c))
                    .count()
                    % 2
                    == 1
            {
                -unsigned
            } else {
                unsigned
            }
        })?;
        validated_output("output", GeometryValue::Volume(volume))
    }
}

/// Naive Surface Nets isosurface extraction (`algorithms::surface_nets`) - see that function's
/// docs for why it's used instead of classic Marching Cubes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VolumeToMesh;
impl NodeSpec for VolumeToMesh {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Volume".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Volume)),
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
impl CpuExecute for VolumeToMesh {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let volume = expect_volume(input(inputs, "input")?)?;
        let mesh = algorithms::surface_nets(&volume);
        validated_output("output", GeometryValue::Mesh(mesh))
    }
}

pub struct VolumeNodesPlugin;
impl Plugin for VolumeNodesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "volume_displace.wgsl");
        app.register_type::<VolumeBox>()
            .register_type::<VolumeSphere>()
            .register_type::<VolumeCombine>()
            .register_type::<VolumeDisplace>()
            .register_type::<SampleVolume>()
            .register_type::<VolumeResolution>()
            .register_type::<MeshToVolume>()
            .register_type::<VolumeToMesh>();
    }
}

#[cfg(test)]
mod tests {
    use snd_exec::{PlainValue, RuntimeValue};

    use super::*;
    use crate::nodes::Cube;

    fn output_volume(outputs: &PortValues, port: &str) -> GeometryVolume {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs[port] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Volume(volume) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected volume")
        };
        volume
    }

    fn raw_input(name: &str, value: GeometryValue) -> PortValues {
        let raw = value.to_raw_value().unwrap();
        [(name.into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into()
    }

    #[test]
    fn volume_box_and_sphere_produce_valid_volumes() {
        let boxed = output_volume(
            &VolumeBox::default().execute(&PortValues::new()).unwrap(),
            "volume",
        );
        assert_eq!(boxed.validate(), Ok(()));
        let sphere = output_volume(
            &VolumeSphere::default().execute(&PortValues::new()).unwrap(),
            "volume",
        );
        assert_eq!(sphere.validate(), Ok(()));
    }

    #[test]
    fn volume_combine_requires_matching_grids() {
        let a = output_volume(
            &VolumeSphere::default().execute(&PortValues::new()).unwrap(),
            "volume",
        );
        let b = output_volume(
            &VolumeSphere {
                radius:     2.0,
                voxel_size: 0.2,
            }
            .execute(&PortValues::new())
            .unwrap(),
            "volume",
        );
        let mut inputs = raw_input("a", GeometryValue::Volume(a));
        inputs.extend(raw_input("b", GeometryValue::Volume(b)));
        assert!(
            VolumeCombine {
                operation: VolumeOperation::Union,
            }
            .execute(&inputs)
            .is_err()
        );
    }

    #[test]
    fn volume_combine_union_takes_the_minimum_distance() {
        let a = output_volume(
            &VolumeSphere::default().execute(&PortValues::new()).unwrap(),
            "volume",
        );
        let b = a.clone();
        let mut inputs = raw_input("a", GeometryValue::Volume(a.clone()));
        inputs.extend(raw_input("b", GeometryValue::Volume(b)));
        let result = output_volume(
            &VolumeCombine {
                operation: VolumeOperation::Union,
            }
            .execute(&inputs)
            .unwrap(),
            "output",
        );
        assert_eq!(result.signed_distances, a.signed_distances);
    }

    #[test]
    fn sample_volume_reads_the_trilinear_field() {
        let volume = output_volume(
            &VolumeSphere::default().execute(&PortValues::new()).unwrap(),
            "volume",
        );
        let mut inputs = raw_input("volume", GeometryValue::Volume(volume));
        inputs.insert(
            "point".into(),
            RuntimeValue::Cpu(PlainValue::Vec3(Vec3::ZERO)),
        );
        let outputs = SampleVolume.execute(&inputs).unwrap();
        let RuntimeValue::Cpu(PlainValue::Float(value)) = outputs["value"] else {
            panic!("expected float")
        };
        assert!(
            value < 0.0,
            "center of a unit sphere should read a negative signed distance"
        );
    }

    #[test]
    fn volume_resolution_covers_the_same_extent_at_a_new_voxel_size() {
        let volume = output_volume(
            &VolumeSphere::default().execute(&PortValues::new()).unwrap(),
            "volume",
        );
        let extent = Vec3::new(
            volume.dimensions.x as f32,
            volume.dimensions.y as f32,
            volume.dimensions.z as f32,
        ) * volume.voxel_size;
        let inputs = raw_input("input", GeometryValue::Volume(volume));
        let outputs = VolumeResolution {
            new_voxel_size: 0.2,
        }
        .execute(&inputs)
        .unwrap();
        let resampled = output_volume(&outputs, "output");
        assert_eq!(resampled.validate(), Ok(()));
        let new_extent = Vec3::new(
            resampled.dimensions.x as f32,
            resampled.dimensions.y as f32,
            resampled.dimensions.z as f32,
        ) * resampled.voxel_size;
        assert!((new_extent - extent).abs().max_element() < 0.4);
    }

    #[test]
    fn mesh_to_volume_then_volume_to_mesh_round_trips_a_cube() {
        let cube_outputs = Cube::default().execute(&PortValues::new()).unwrap();
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &cube_outputs["mesh"] else {
            panic!("expected raw geometry")
        };
        let mesh_value = GeometryValue::from_raw_value(raw).unwrap();

        let volume_outputs = MeshToVolume::default()
            .execute(&raw_input("input", mesh_value))
            .unwrap();
        let volume = output_volume(&volume_outputs, "output");
        assert_eq!(volume.validate(), Ok(()));

        let mesh_outputs = VolumeToMesh
            .execute(&raw_input("input", GeometryValue::Volume(volume)))
            .unwrap();
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &mesh_outputs["output"] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Mesh(mesh) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected mesh")
        };
        assert!(!mesh.corner_vertex_indices.is_empty());
        assert_eq!(mesh.validate(), Ok(()));
    }
}
