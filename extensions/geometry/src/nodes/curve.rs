//! Curve primitives, resampling, and `CurveToMesh` sweeping.

use std::f32::consts::TAU;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use super::value::{expect_curve, expect_mesh, input, validated_output};
use crate::{
    AttributeDomain, AttributeValues, GeometryAttributes, GeometryCurve, GeometryMesh,
    GeometryTypeSystem, GeometryValue, POSITION_ATTRIBUTE, PortType, Type, algorithms,
};

const MAX_SEGMENTS: u32 = 4_096;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum CurveFamily {
    #[default]
    Line,
    Circle,
    Bezier,
}

fn cubic_bezier(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let mt = 1.0 - t;
    p0 * mt * mt * mt + p1 * 3.0 * mt * mt * t + p2 * 3.0 * mt * t * t + p3 * t * t * t
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CurvePrimitive {
    pub family:     CurveFamily,
    pub start:      Vec3,
    pub end:        Vec3,
    pub radius:     f32,
    pub vertices:   u32,
    pub control_0:  Vec3,
    pub control_1:  Vec3,
    pub control_2:  Vec3,
    pub control_3:  Vec3,
    pub resolution: u32,
}
impl Default for CurvePrimitive {
    fn default() -> Self {
        Self {
            family:     CurveFamily::Line,
            start:      Vec3::new(-0.5, 0.0, 0.0),
            end:        Vec3::new(0.5, 0.0, 0.0),
            radius:     1.0,
            vertices:   32,
            control_0:  Vec3::new(-0.5, 0.0, 0.0),
            control_1:  Vec3::new(-0.17, 1.0, 0.0),
            control_2:  Vec3::new(0.17, -1.0, 0.0),
            control_3:  Vec3::new(0.5, 0.0, 0.0),
            resolution: 16,
        }
    }
}
impl NodeSpec for CurvePrimitive {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Curve".into()) }

    fn ports(&self) -> Ports {
        [(
            "curve".into(),
            PortDescriptor::output(PortType::exact(Type::Curve)),
        )]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for CurvePrimitive {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        let (positions, cyclic) = match self.family {
            CurveFamily::Line => (vec![self.start, self.end], false),
            CurveFamily::Circle => {
                algorithms::require_positive("radius", self.radius)?;
                if !(3..=MAX_SEGMENTS).contains(&self.vertices) {
                    return Err(ExecutionError::NodeFailed {
                        message: format!("vertices must be between 3 and {MAX_SEGMENTS}"),
                    });
                }
                let positions = (0..self.vertices)
                    .map(|i| {
                        let angle = TAU * i as f32 / self.vertices as f32;
                        Vec3::new(angle.cos() * self.radius, angle.sin() * self.radius, 0.0)
                    })
                    .collect();
                (positions, true)
            },
            CurveFamily::Bezier => {
                if !(2..=MAX_SEGMENTS).contains(&self.resolution) {
                    return Err(ExecutionError::NodeFailed {
                        message: format!("resolution must be between 2 and {MAX_SEGMENTS}"),
                    });
                }
                let positions = (0..=self.resolution)
                    .map(|i| {
                        let t = i as f32 / self.resolution as f32;
                        cubic_bezier(
                            self.control_0,
                            self.control_1,
                            self.control_2,
                            self.control_3,
                            t,
                        )
                    })
                    .collect();
                (positions, false)
            },
        };
        let point_count = positions.len() as u32;
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(positions),
        );
        let curve = GeometryCurve {
            spline_offsets: vec![0, point_count],
            cyclic: vec![cyclic],
            attributes,
        };
        validated_output("curve", GeometryValue::Curve(curve))
    }
}

fn resample_polyline(points: &[Vec3], cyclic: bool, count: u32) -> Vec<Vec3> {
    if points.len() < 2 || count == 0 {
        return points.to_vec();
    }
    let mut segment_points = points.to_vec();
    if cyclic {
        segment_points.push(points[0]);
    }
    let mut cumulative = vec![0.0f32];
    for pair in segment_points.windows(2) {
        cumulative.push(cumulative.last().unwrap() + pair[0].distance(pair[1]));
    }
    let total = *cumulative.last().unwrap();
    if total <= 0.0 {
        return vec![points[0]; count as usize];
    }
    let divisor = if cyclic {
        count
    } else {
        count.saturating_sub(1).max(1)
    };
    (0..count)
        .map(|i| {
            let target = total * i as f32 / divisor as f32;
            let end_index = cumulative
                .iter()
                .position(|&c| c >= target)
                .unwrap_or(cumulative.len() - 1)
                .max(1);
            let segment_index = end_index - 1;
            let (seg_start, seg_end) = (cumulative[segment_index], cumulative[end_index]);
            let t = if seg_end > seg_start {
                (target - seg_start) / (seg_end - seg_start)
            } else {
                0.0
            };
            segment_points[segment_index].lerp(segment_points[segment_index + 1], t)
        })
        .collect()
}

/// Redistributes a Curve's points evenly along each spline's arc length. v1 keeps only
/// `position` on the result - other named attributes have no well-defined resample.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ResampleCurve {
    pub points_per_spline: u32,
}
impl Default for ResampleCurve {
    fn default() -> Self {
        Self {
            points_per_spline: 16,
        }
    }
}
impl NodeSpec for ResampleCurve {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Curve".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(Type::Curve)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(Type::Curve)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }
}
impl CpuExecute for ResampleCurve {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        if !(2..=MAX_SEGMENTS).contains(&self.points_per_spline) {
            return Err(ExecutionError::NodeFailed {
                message: format!("points_per_spline must be between 2 and {MAX_SEGMENTS}"),
            });
        }
        let curve = expect_curve(input(inputs, "input")?)?;
        let positions = match curve
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
        {
            Some(AttributeValues::Vec3F32(values)) => values.clone(),
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: "curve has no position attribute".into(),
                });
            },
        };
        let mut new_positions = Vec::new();
        let mut new_offsets = vec![0u32];
        for (index, window) in curve.spline_offsets.windows(2).enumerate() {
            let start = window[0] as usize;
            let end = window[1] as usize;
            let cyclic = curve.cyclic.get(index).copied().unwrap_or(false);
            let resampled =
                resample_polyline(&positions[start..end], cyclic, self.points_per_spline);
            new_positions.extend(resampled);
            new_offsets.push(new_positions.len() as u32);
        }
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(new_positions),
        );
        let result = GeometryCurve {
            spline_offsets: new_offsets,
            cyclic: curve.cyclic.clone(),
            attributes,
        };
        validated_output("output", GeometryValue::Curve(result))
    }
}

/// Sweeps a profile Mesh's Point-domain positions (taken as a single cross-section ring, in index
/// order, ignoring the profile's own face topology - a v1 scoping choice) along a Curve, using a
/// simple iteratively-perpendicularized frame rather than exact parallel transport. v1 keeps only
/// `position` on the result.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CurveToMesh;
impl NodeSpec for CurveToMesh {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Curve".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "curve".into(),
                PortDescriptor::input(PortType::exact(Type::Curve)),
            ),
            (
                "profile".into(),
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
impl CpuExecute for CurveToMesh {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let curve = expect_curve(input(inputs, "curve")?)?;
        let profile = expect_mesh(input(inputs, "profile")?)?;
        let curve_positions = match curve
            .attributes
            .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
        {
            Some(AttributeValues::Vec3F32(values)) => values.clone(),
            _ => {
                return Err(ExecutionError::NodeFailed {
                    message: "curve has no position attribute".into(),
                });
            },
        };
        let profile_positions = algorithms::mesh_positions(&profile)
            .ok_or_else(|| ExecutionError::NodeFailed {
                message: "profile has no position attribute".into(),
            })?
            .to_vec();
        let ring_size = profile_positions.len();
        if ring_size < 2 {
            return Err(ExecutionError::NodeFailed {
                message: "profile must have at least 2 points".into(),
            });
        }

        let mut all_positions = Vec::new();
        let mut face_offsets = vec![0u32];
        let mut corner_vertex_indices = Vec::new();

        for (spline_index, window) in curve.spline_offsets.windows(2).enumerate() {
            let start = window[0] as usize;
            let end = window[1] as usize;
            let cyclic = curve.cyclic.get(spline_index).copied().unwrap_or(false);
            let mut path = curve_positions[start..end].to_vec();
            if path.len() < 2 {
                continue;
            }
            if cyclic {
                path.push(path[0]);
            }
            let ring_count = path.len();

            let tangents: Vec<Vec3> = (0..ring_count)
                .map(|i| {
                    let prev = path[i.saturating_sub(1)];
                    let next = path[(i + 1).min(ring_count - 1)];
                    (next - prev).normalize_or_zero()
                })
                .collect();

            let mut up = tangents[0].any_orthogonal_vector().normalize_or_zero();
            let mut ring_starts = Vec::with_capacity(ring_count);
            for i in 0..ring_count {
                let tangent = tangents[i];
                let mut right = tangent.cross(up);
                if right.length_squared() < 1.0e-12 {
                    right = tangent.any_orthogonal_vector();
                }
                let right = right.normalize_or_zero();
                let plane_up = right.cross(tangent).normalize_or_zero();
                up = plane_up;
                ring_starts.push(all_positions.len() as u32);
                for &profile_point in &profile_positions {
                    all_positions
                        .push(path[i] + right * profile_point.x + plane_up * profile_point.y);
                }
            }

            let side_rings = if cyclic { ring_count } else { ring_count - 1 };
            for i in 0..side_rings {
                let next_i = (i + 1) % ring_count;
                for j in 0..ring_size {
                    let nj = (j + 1) % ring_size;
                    let a = ring_starts[i] + j as u32;
                    let b = ring_starts[i] + nj as u32;
                    let c = ring_starts[next_i] + nj as u32;
                    let d = ring_starts[next_i] + j as u32;
                    corner_vertex_indices.extend([a, b, c, d]);
                    face_offsets.push(corner_vertex_indices.len() as u32);
                }
            }
            if !cyclic {
                let mut start_cap: Vec<u32> =
                    (0..ring_size as u32).map(|j| ring_starts[0] + j).collect();
                start_cap.reverse();
                corner_vertex_indices.extend(start_cap);
                face_offsets.push(corner_vertex_indices.len() as u32);
                let end_cap: Vec<u32> = (0..ring_size as u32)
                    .map(|j| ring_starts[ring_count - 1] + j)
                    .collect();
                corner_vertex_indices.extend(end_cap);
                face_offsets.push(corner_vertex_indices.len() as u32);
            }
        }

        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(all_positions),
        );
        let mesh = GeometryMesh {
            face_offsets,
            corner_vertex_indices,
            attributes,
        };
        validated_output("output", GeometryValue::Mesh(mesh))
    }
}

pub struct CurveNodesPlugin;
impl Plugin for CurveNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<CurvePrimitive>()
            .register_type::<ResampleCurve>()
            .register_type::<CurveToMesh>();
    }
}

#[cfg(test)]
mod tests {
    use snd_exec::{PlainValue, RuntimeValue};

    use super::{super::primitives::Circle as CircleNode, *};

    fn raw_input(name: &str, value: GeometryValue) -> PortValues {
        let raw = value.to_raw_value().unwrap();
        [(name.into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into()
    }

    fn output_curve(outputs: &PortValues, port: &str) -> GeometryCurve {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs[port] else {
            panic!("expected raw geometry")
        };
        let GeometryValue::Curve(curve) = GeometryValue::from_raw_value(raw).unwrap() else {
            panic!("expected curve")
        };
        curve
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
    fn curve_primitive_families_produce_valid_curves() {
        for family in [CurveFamily::Line, CurveFamily::Circle, CurveFamily::Bezier] {
            let node = CurvePrimitive {
                family,
                ..Default::default()
            };
            let curve = output_curve(&node.execute(&PortValues::new()).unwrap(), "curve");
            assert_eq!(curve.validate(), Ok(()));
        }
    }

    #[test]
    fn resample_curve_produces_the_requested_point_count() {
        let curve = output_curve(
            &CurvePrimitive {
                family: CurveFamily::Circle,
                ..Default::default()
            }
            .execute(&PortValues::new())
            .unwrap(),
            "curve",
        );
        let result = output_curve(
            &ResampleCurve {
                points_per_spline: 8,
            }
            .execute(&raw_input("input", GeometryValue::Curve(curve)))
            .unwrap(),
            "output",
        );
        assert_eq!(result.spline_offsets, vec![0, 8]);
        assert_eq!(result.validate(), Ok(()));
    }

    #[test]
    fn curve_to_mesh_sweeps_a_profile_along_a_line() {
        let curve = output_curve(
            &CurvePrimitive {
                family: CurveFamily::Line,
                start: Vec3::ZERO,
                end: Vec3::new(0.0, 0.0, 5.0),
                ..Default::default()
            }
            .execute(&PortValues::new())
            .unwrap(),
            "curve",
        );
        let profile_outputs = CircleNode {
            radius:   0.5,
            vertices: 8,
        }
        .execute(&PortValues::new())
        .unwrap();
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &profile_outputs["mesh"] else {
            panic!("expected raw geometry")
        };
        let profile = GeometryValue::from_raw_value(raw).unwrap();

        let mut inputs = raw_input("curve", GeometryValue::Curve(curve));
        inputs.extend(raw_input("profile", profile));
        let result = output_mesh(&CurveToMesh.execute(&inputs).unwrap());
        assert_eq!(result.validate(), Ok(()));
        assert_eq!(result.face_offsets.len() - 1, 8 + 2);
    }
}
