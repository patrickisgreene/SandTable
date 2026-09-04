use std::collections::{BTreeMap, BTreeSet};

use bevy::{
    math::{DVec2, DVec3, DVec4, I64Vec2, I64Vec3, I64Vec4, U64Vec2, U64Vec3, U64Vec4},
    prelude::*,
};
use derive_more::{Display, Error};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_file::RawValue;

use crate::{POSITION_ATTRIBUTE, Type};

/// Runtime envelope for values passed between Geometry nodes.
///
/// The declared port type still determines which variant is expected. The envelope gives the
/// registry-free CPU executor one stable RON payload while retaining an explicit variant check at
/// node boundaries.
#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum GeometryValue {
    Points(GeometryPoints),
    Curve(GeometryCurve),
    Volume(GeometryVolume),
    Mesh(GeometryMesh),
}

impl GeometryValue {
    pub fn to_raw_value(&self) -> Result<RawValue, String> {
        Ok(RawValue {
            type_path: Self::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode geometry value: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &RawValue) -> Result<Self, String> {
        if value.type_path != Self::type_path() {
            return Err(format!(
                "expected {}, found {}",
                Self::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode geometry value: {error}"))
    }

    pub fn validate(&self) -> Result<(), Vec<GeometryValidationError>> {
        match self {
            Self::Points(value) => value.validate(),
            Self::Curve(value) => value.validate(),
            Self::Volume(value) => value.validate(),
            Self::Mesh(value) => value.validate(),
        }
    }
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize
)]
pub enum AttributeDomain {
    #[default]
    Point,
    Edge,
    Face,
    Corner,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct AttributeKey {
    pub name:   SmolStr,
    pub domain: AttributeDomain,
}

impl AttributeKey {
    pub fn new(name: impl Into<SmolStr>, domain: AttributeDomain) -> Self {
        Self {
            name: name.into(),
            domain,
        }
    }
}

/// Stable, serializable counterpart of Bevy's `Transform` for attribute storage.
#[derive(Debug, Clone, Copy, PartialEq, Reflect, Serialize, Deserialize)]
pub struct TransformValue {
    pub translation: Vec3,
    pub rotation:    Quat,
    pub scale:       Vec3,
}

impl Default for TransformValue {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation:    Quat::IDENTITY,
            scale:       Vec3::ONE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum AttributeValues {
    Bool(Vec<bool>),
    String(Vec<SmolStr>),
    I32(Vec<i32>),
    U32(Vec<u32>),
    I64(Vec<i64>),
    U64(Vec<u64>),
    F32(Vec<f32>),
    F64(Vec<f64>),
    Vec2I32(Vec<IVec2>),
    Vec3I32(Vec<IVec3>),
    Vec4I32(Vec<IVec4>),
    Vec2U32(Vec<UVec2>),
    Vec3U32(Vec<UVec3>),
    Vec4U32(Vec<UVec4>),
    Vec2I64(Vec<I64Vec2>),
    Vec3I64(Vec<I64Vec3>),
    Vec4I64(Vec<I64Vec4>),
    Vec2U64(Vec<U64Vec2>),
    Vec3U64(Vec<U64Vec3>),
    Vec4U64(Vec<U64Vec4>),
    Vec2F32(Vec<Vec2>),
    Vec3F32(Vec<Vec3>),
    Vec4F32(Vec<Vec4>),
    Vec2F64(Vec<DVec2>),
    Vec3F64(Vec<DVec3>),
    Vec4F64(Vec<DVec4>),
    Mat3F32(Vec<Mat3>),
    Mat4F32(Vec<Mat4>),
    Transform(Vec<TransformValue>),
}

impl AttributeValues {
    pub fn ty(&self) -> Type {
        match self {
            Self::Bool(_) => Type::Bool,
            Self::String(_) => Type::String,
            Self::I32(_) => Type::I32,
            Self::U32(_) => Type::U32,
            Self::I64(_) => Type::I64,
            Self::U64(_) => Type::U64,
            Self::F32(_) => Type::F32,
            Self::F64(_) => Type::F64,
            Self::Vec2I32(_) => Type::Vec2I32,
            Self::Vec3I32(_) => Type::Vec3I32,
            Self::Vec4I32(_) => Type::Vec4I32,
            Self::Vec2U32(_) => Type::Vec2U32,
            Self::Vec3U32(_) => Type::Vec3U32,
            Self::Vec4U32(_) => Type::Vec4U32,
            Self::Vec2I64(_) => Type::Vec2I64,
            Self::Vec3I64(_) => Type::Vec3I64,
            Self::Vec4I64(_) => Type::Vec4I64,
            Self::Vec2U64(_) => Type::Vec2U64,
            Self::Vec3U64(_) => Type::Vec3U64,
            Self::Vec4U64(_) => Type::Vec4U64,
            Self::Vec2F32(_) => Type::Vec2F32,
            Self::Vec3F32(_) => Type::Vec3F32,
            Self::Vec4F32(_) => Type::Vec4F32,
            Self::Vec2F64(_) => Type::Vec2F64,
            Self::Vec3F64(_) => Type::Vec3F64,
            Self::Vec4F64(_) => Type::Vec4F64,
            Self::Mat3F32(_) => Type::Mat3F32,
            Self::Mat4F32(_) => Type::Mat4F32,
            Self::Transform(_) => Type::Transform,
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Bool(v) => v.len(),
            Self::String(v) => v.len(),
            Self::I32(v) => v.len(),
            Self::U32(v) => v.len(),
            Self::I64(v) => v.len(),
            Self::U64(v) => v.len(),
            Self::F32(v) => v.len(),
            Self::F64(v) => v.len(),
            Self::Vec2I32(v) => v.len(),
            Self::Vec3I32(v) => v.len(),
            Self::Vec4I32(v) => v.len(),
            Self::Vec2U32(v) => v.len(),
            Self::Vec3U32(v) => v.len(),
            Self::Vec4U32(v) => v.len(),
            Self::Vec2I64(v) => v.len(),
            Self::Vec3I64(v) => v.len(),
            Self::Vec4I64(v) => v.len(),
            Self::Vec2U64(v) => v.len(),
            Self::Vec3U64(v) => v.len(),
            Self::Vec4U64(v) => v.len(),
            Self::Vec2F32(v) => v.len(),
            Self::Vec3F32(v) => v.len(),
            Self::Vec4F32(v) => v.len(),
            Self::Vec2F64(v) => v.len(),
            Self::Vec3F64(v) => v.len(),
            Self::Vec4F64(v) => v.len(),
            Self::Mat3F32(v) => v.len(),
            Self::Mat4F32(v) => v.len(),
            Self::Transform(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool { self.len() == 0 }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
/// Named attributes keyed by both name and domain.
///
/// Mutation is intentionally permissive; call the owning artifact's `validate` method before
/// execution or persistence to enforce domain sizes and reserved-channel contracts.
pub struct GeometryAttributes(pub BTreeMap<AttributeKey, AttributeValues>);

impl GeometryAttributes {
    pub fn get(&self, name: &str, domain: AttributeDomain) -> Option<&AttributeValues> {
        self.0.get(&AttributeKey::new(name, domain))
    }

    pub fn insert(
        &mut self,
        name: impl Into<SmolStr>,
        domain: AttributeDomain,
        values: AttributeValues,
    ) -> Option<AttributeValues> {
        self.0.insert(AttributeKey::new(name, domain), values)
    }

    pub fn remove(&mut self, name: &str, domain: AttributeDomain) -> Option<AttributeValues> {
        self.0.remove(&AttributeKey::new(name, domain))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&AttributeKey, &AttributeValues)> { self.0.iter() }
}

#[derive(Debug, Clone, PartialEq, Eq, Display, Error)]
pub enum GeometryValidationError {
    #[display("required Point-domain position attribute is missing")]
    MissingPosition,
    #[display("position must have type vec3<f32>, found {found}")]
    InvalidPositionType { found: Type },
    #[display("reserved attribute '{name}' must be {expected}")]
    InvalidReservedAttribute {
        name:     SmolStr,
        expected: SmolStr,
    },
    #[display("attribute '{name}' contains a non-finite value")]
    NonFiniteAttribute { name: SmolStr },
    #[display("domain {domain:?} is unsupported by this primitive")]
    UnsupportedDomain { domain: AttributeDomain },
    #[display("attribute '{name}' on {domain:?} has {actual} values; expected {expected}")]
    AttributeLength {
        name:     SmolStr,
        domain:   AttributeDomain,
        expected: usize,
        actual:   usize,
    },
    #[display("offset list must begin at zero and end at {element_count}")]
    InvalidOffsets { element_count: usize },
    #[display("cyclic flag count {actual} does not match spline count {expected}")]
    CyclicCount { expected: usize, actual: usize },
    #[display("face {face} contains fewer than three corners")]
    DegenerateFace { face: usize },
    #[display("corner {corner} references vertex {vertex}, but point count is {point_count}")]
    InvalidVertexIndex {
        corner:      usize,
        vertex:      u32,
        point_count: usize,
    },
    #[display("volume voxel size must be finite and greater than zero")]
    InvalidVoxelSize,
    #[display("volume dimensions must all be greater than zero")]
    InvalidVolumeDimensions,
    #[display("volume origin and samples must contain only finite values")]
    NonFiniteVolume,
    #[display("volume dimensions overflow the addressable sample count")]
    VolumeSizeOverflow,
    #[display("volume contains {actual} samples; expected {expected}")]
    VolumeSampleCount { expected: usize, actual: usize },
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
/// A point cloud whose required positions live in the Point-domain `position` attribute.
/// `Default` is an empty builder state and does not validate until position is supplied.
pub struct GeometryPoints {
    pub attributes: GeometryAttributes,
}

impl GeometryPoints {
    pub fn validate(&self) -> Result<(), Vec<GeometryValidationError>> {
        let count = position_count(&self.attributes)?;
        validate_attributes(&self.attributes, &[(AttributeDomain::Point, count)])
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
/// One or more curves sharing a Point-domain attribute store.
///
/// `spline_offsets` starts at zero and ends at the point count; `cyclic` contains one flag for
/// every adjacent offset pair.
pub struct GeometryCurve {
    pub spline_offsets: Vec<u32>,
    pub cyclic:         Vec<bool>,
    pub attributes:     GeometryAttributes,
}

impl GeometryCurve {
    pub fn validate(&self) -> Result<(), Vec<GeometryValidationError>> {
        let count = position_count(&self.attributes)?;
        let mut errors = validate_offsets(&self.spline_offsets, count);
        let splines = self.spline_offsets.len().saturating_sub(1);
        if self.cyclic.len() != splines {
            errors.push(GeometryValidationError::CyclicCount {
                expected: splines,
                actual:   self.cyclic.len(),
            });
        }
        errors.extend(validate_attributes_errors(
            &self.attributes,
            &[(AttributeDomain::Point, count)],
        ));
        finish(errors)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
/// Polygon mesh using a face-corner topology capable of preserving n-gons.
///
/// Faces are ranges in `corner_vertex_indices`. Edge-domain attributes follow [`Self::edges`]'s
/// deterministic sorted undirected-edge order.
pub struct GeometryMesh {
    pub face_offsets:          Vec<u32>,
    pub corner_vertex_indices: Vec<u32>,
    pub attributes:            GeometryAttributes,
}

impl GeometryMesh {
    pub fn edges(&self) -> Vec<[u32; 2]> {
        let topology_is_indexable = self.face_offsets.first() == Some(&0)
            && self.face_offsets.last().copied()
                == u32::try_from(self.corner_vertex_indices.len()).ok()
            && self.face_offsets.windows(2).all(|pair| pair[0] <= pair[1]);
        if !topology_is_indexable {
            return Vec::new();
        }
        let mut edges = BTreeSet::new();
        for face in self.face_offsets.windows(2) {
            let corners = &self.corner_vertex_indices[face[0] as usize..face[1] as usize];
            for (a, b) in corners
                .iter()
                .zip(corners.iter().cycle().skip(1))
                .take(corners.len())
            {
                edges.insert([(*a).min(*b), (*a).max(*b)]);
            }
        }
        edges.into_iter().collect()
    }

    pub fn validate(&self) -> Result<(), Vec<GeometryValidationError>> {
        let points = position_count(&self.attributes)?;
        let mut errors = validate_offsets(&self.face_offsets, self.corner_vertex_indices.len());
        if errors.is_empty() {
            for (face, offsets) in self.face_offsets.windows(2).enumerate() {
                if offsets[1] - offsets[0] < 3 {
                    errors.push(GeometryValidationError::DegenerateFace { face });
                }
            }
        }
        for (corner, vertex) in self.corner_vertex_indices.iter().copied().enumerate() {
            if vertex as usize >= points {
                errors.push(GeometryValidationError::InvalidVertexIndex {
                    corner,
                    vertex,
                    point_count: points,
                });
            }
        }
        let counts = [
            (AttributeDomain::Point, points),
            (AttributeDomain::Edge, self.edges().len()),
            (
                AttributeDomain::Face,
                self.face_offsets.len().saturating_sub(1),
            ),
            (AttributeDomain::Corner, self.corner_vertex_indices.len()),
        ];
        errors.extend(validate_attributes_errors(&self.attributes, &counts));
        finish(errors)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
/// Dense x-major signed-distance grid. Volume samples are structural and have no mesh domain.
/// `Default` is an invalid empty builder state; dimensions and voxel size must be configured.
pub struct GeometryVolume {
    pub origin:           Vec3,
    pub voxel_size:       f32,
    pub dimensions:       UVec3,
    pub signed_distances: Vec<f32>,
}

impl GeometryVolume {
    pub fn expected_sample_count(&self) -> Option<usize> {
        (self.dimensions.x as usize)
            .checked_mul(self.dimensions.y as usize)?
            .checked_mul(self.dimensions.z as usize)
    }

    pub fn sample_index(&self, coordinate: UVec3) -> Option<usize> {
        (coordinate.cmplt(self.dimensions).all()).then(|| {
            coordinate.x as usize
                + self.dimensions.x as usize
                    * (coordinate.y as usize + self.dimensions.y as usize * coordinate.z as usize)
        })
    }

    pub fn validate(&self) -> Result<(), Vec<GeometryValidationError>> {
        let mut errors = Vec::new();
        if self.dimensions.min_element() == 0 {
            errors.push(GeometryValidationError::InvalidVolumeDimensions);
        }
        if !self.voxel_size.is_finite() || self.voxel_size <= 0.0 {
            errors.push(GeometryValidationError::InvalidVoxelSize);
        }
        if !self.origin.is_finite() || self.signed_distances.iter().any(|value| !value.is_finite())
        {
            errors.push(GeometryValidationError::NonFiniteVolume);
        }
        match self.expected_sample_count() {
            Some(expected) if expected != self.signed_distances.len() => {
                errors.push(GeometryValidationError::VolumeSampleCount {
                    expected,
                    actual: self.signed_distances.len(),
                })
            },
            None => errors.push(GeometryValidationError::VolumeSizeOverflow),
            _ => {},
        }
        finish(errors)
    }
}

fn position_count(attributes: &GeometryAttributes) -> Result<usize, Vec<GeometryValidationError>> {
    match attributes.get(POSITION_ATTRIBUTE, AttributeDomain::Point) {
        Some(AttributeValues::Vec3F32(values)) => Ok(values.len()),
        Some(values) => Err(vec![GeometryValidationError::InvalidPositionType {
            found: values.ty(),
        }]),
        None => Err(vec![GeometryValidationError::MissingPosition]),
    }
}

fn validate_offsets(offsets: &[u32], element_count: usize) -> Vec<GeometryValidationError> {
    let valid = offsets.first() == Some(&0)
        && offsets.last().copied() == u32::try_from(element_count).ok()
        && offsets.windows(2).all(|pair| pair[0] <= pair[1]);
    (!valid)
        .then_some(GeometryValidationError::InvalidOffsets { element_count })
        .into_iter()
        .collect()
}

fn validate_attributes(
    attributes: &GeometryAttributes,
    counts: &[(AttributeDomain, usize)],
) -> Result<(), Vec<GeometryValidationError>> {
    finish(validate_attributes_errors(attributes, counts))
}

fn validate_attributes_errors(
    attributes: &GeometryAttributes,
    counts: &[(AttributeDomain, usize)],
) -> Vec<GeometryValidationError> {
    attributes
        .iter()
        .filter_map(|(key, values)| {
            let Some((_, expected)) = counts.iter().find(|(domain, _)| *domain == key.domain)
            else {
                return Some(GeometryValidationError::UnsupportedDomain { domain: key.domain });
            };
            if *expected != values.len() {
                return Some(GeometryValidationError::AttributeLength {
                    name:     key.name.clone(),
                    domain:   key.domain,
                    expected: *expected,
                    actual:   values.len(),
                });
            }
            reserved_attribute_error(key, values).or_else(|| non_finite_error(key, values))
        })
        .collect()
}

fn reserved_attribute_error(
    key: &AttributeKey,
    values: &AttributeValues,
) -> Option<GeometryValidationError> {
    use crate::{
        COLOR_ATTRIBUTE, NORMAL_ATTRIBUTE, SOURCE_FEATURE_ID, TANGENT_ATTRIBUTE, UV_ATTRIBUTE,
    };
    let valid = match key.name.as_str() {
        POSITION_ATTRIBUTE => {
            key.domain == AttributeDomain::Point && matches!(values, AttributeValues::Vec3F32(_))
        },
        NORMAL_ATTRIBUTE => {
            matches!(key.domain, AttributeDomain::Point | AttributeDomain::Corner)
                && matches!(values, AttributeValues::Vec3F32(_))
        },
        UV_ATTRIBUTE => {
            key.domain == AttributeDomain::Corner && matches!(values, AttributeValues::Vec2F32(_))
        },
        TANGENT_ATTRIBUTE => {
            key.domain == AttributeDomain::Corner && matches!(values, AttributeValues::Vec4F32(_))
        },
        COLOR_ATTRIBUTE => {
            matches!(key.domain, AttributeDomain::Point | AttributeDomain::Corner)
                && matches!(values, AttributeValues::Vec4F32(_))
        },
        SOURCE_FEATURE_ID => {
            matches!(key.domain, AttributeDomain::Point | AttributeDomain::Face)
                && matches!(values, AttributeValues::U64(_))
        },
        _ => return None,
    };
    (!valid).then(|| GeometryValidationError::InvalidReservedAttribute {
        name:     key.name.clone(),
        expected: match key.name.as_str() {
            POSITION_ATTRIBUTE => "Point vec3<f32>",
            NORMAL_ATTRIBUTE => "Point/Corner vec3<f32>",
            UV_ATTRIBUTE => "Corner vec2<f32>",
            TANGENT_ATTRIBUTE => "Corner vec4<f32>",
            COLOR_ATTRIBUTE => "Point/Corner vec4<f32>",
            SOURCE_FEATURE_ID => "Point/Face U64",
            _ => unreachable!(),
        }
        .into(),
    })
}

fn non_finite_error(
    key: &AttributeKey,
    values: &AttributeValues,
) -> Option<GeometryValidationError> {
    let finite = match values {
        AttributeValues::F32(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::F64(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Vec2F32(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Vec3F32(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Vec4F32(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Vec2F64(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Vec3F64(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Vec4F64(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Mat3F32(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Mat4F32(v) => v.iter().all(|v| v.is_finite()),
        AttributeValues::Transform(v) => v
            .iter()
            .all(|v| v.translation.is_finite() && v.rotation.is_finite() && v.scale.is_finite()),
        _ => true,
    };
    (!finite).then(|| GeometryValidationError::NonFiniteAttribute {
        name: key.name.clone(),
    })
}

fn finish(errors: Vec<GeometryValidationError>) -> Result<(), Vec<GeometryValidationError>> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributes(positions: Vec<Vec3>) -> GeometryAttributes {
        GeometryAttributes(
            [(
                AttributeKey::new(POSITION_ATTRIBUTE, AttributeDomain::Point),
                AttributeValues::Vec3F32(positions),
            )]
            .into(),
        )
    }

    #[test]
    fn identical_names_are_distinct_across_domains() {
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            "weight",
            AttributeDomain::Point,
            AttributeValues::F32(vec![1.0]),
        );
        attributes.insert(
            "weight",
            AttributeDomain::Face,
            AttributeValues::F32(vec![2.0]),
        );
        assert_eq!(attributes.0.len(), 2);
    }

    #[test]
    fn mesh_supports_ngons_and_derives_stable_edges() {
        let mesh = GeometryMesh {
            face_offsets:          vec![0, 4],
            corner_vertex_indices: vec![0, 1, 2, 3],
            attributes:            attributes(vec![Vec3::ZERO; 4]),
        };
        assert_eq!(mesh.validate(), Ok(()));
        assert_eq!(mesh.edges(), vec![[0, 1], [0, 3], [1, 2], [2, 3]]);
    }

    #[test]
    fn volume_uses_x_major_indexing() {
        let volume = GeometryVolume {
            origin:           Vec3::ZERO,
            voxel_size:       1.0,
            dimensions:       UVec3::new(2, 3, 4),
            signed_distances: vec![0.0; 24],
        };
        assert_eq!(volume.validate(), Ok(()));
        assert_eq!(volume.sample_index(UVec3::new(1, 2, 3)), Some(23));
    }

    #[test]
    fn points_and_curves_validate_required_structure() {
        assert_eq!(
            GeometryPoints::default().validate(),
            Err(vec![GeometryValidationError::MissingPosition])
        );
        let curve = GeometryCurve {
            spline_offsets: vec![0, 3],
            cyclic:         vec![],
            attributes:     attributes(vec![Vec3::ZERO; 3]),
        };
        assert!(
            matches!(curve.validate(), Err(errors) if errors == vec![GeometryValidationError::CyclicCount { expected: 1, actual: 0 }])
        );
    }

    #[test]
    fn reserved_channels_validate_domain_and_type() {
        let mut points = GeometryPoints {
            attributes: attributes(vec![Vec3::ZERO]),
        };
        points.attributes.insert(
            crate::UV_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec2F32(vec![Vec2::ZERO]),
        );
        assert!(
            matches!(points.validate(), Err(errors) if errors.iter().any(|error| matches!(error, GeometryValidationError::InvalidReservedAttribute { .. })))
        );
    }

    #[test]
    fn attribute_value_families_roundtrip_through_ron() {
        let values = vec![
            AttributeValues::Bool(vec![]),
            AttributeValues::String(vec![]),
            AttributeValues::I32(vec![]),
            AttributeValues::U32(vec![]),
            AttributeValues::I64(vec![]),
            AttributeValues::U64(vec![]),
            AttributeValues::F32(vec![]),
            AttributeValues::F64(vec![]),
            AttributeValues::Vec2I32(vec![]),
            AttributeValues::Vec3I32(vec![]),
            AttributeValues::Vec4I32(vec![]),
            AttributeValues::Vec2U32(vec![]),
            AttributeValues::Vec3U32(vec![]),
            AttributeValues::Vec4U32(vec![]),
            AttributeValues::Vec2I64(vec![]),
            AttributeValues::Vec3I64(vec![]),
            AttributeValues::Vec4I64(vec![]),
            AttributeValues::Vec2U64(vec![]),
            AttributeValues::Vec3U64(vec![]),
            AttributeValues::Vec4U64(vec![]),
            AttributeValues::Vec2F32(vec![]),
            AttributeValues::Vec3F32(vec![]),
            AttributeValues::Vec4F32(vec![]),
            AttributeValues::Vec2F64(vec![]),
            AttributeValues::Vec3F64(vec![]),
            AttributeValues::Vec4F64(vec![]),
            AttributeValues::Mat3F32(vec![]),
            AttributeValues::Mat4F32(vec![]),
            AttributeValues::Transform(vec![]),
        ];
        for value in values {
            let encoded = ron::ser::to_string(&value).unwrap();
            assert_eq!(ron::from_str::<AttributeValues>(&encoded).unwrap(), value);
        }
    }

    #[test]
    fn every_artifact_roundtrips_through_ron() {
        let points = GeometryPoints {
            attributes: attributes(vec![Vec3::ZERO]),
        };
        let curve = GeometryCurve {
            spline_offsets: vec![0, 1],
            cyclic:         vec![false],
            attributes:     points.attributes.clone(),
        };
        let mesh = GeometryMesh {
            face_offsets:          vec![0, 3],
            corner_vertex_indices: vec![0, 1, 2],
            attributes:            attributes(vec![Vec3::ZERO; 3]),
        };
        let volume = GeometryVolume {
            origin:           Vec3::ZERO,
            voxel_size:       0.5,
            dimensions:       UVec3::ONE,
            signed_distances: vec![0.0],
        };
        macro_rules! roundtrip {
            ($value:expr, $ty:ty) => {{
                let value = $value;
                let encoded = ron::ser::to_string(&value).unwrap();
                assert_eq!(ron::from_str::<$ty>(&encoded).unwrap(), value);
            }};
        }
        roundtrip!(points, GeometryPoints);
        roundtrip!(curve, GeometryCurve);
        roundtrip!(mesh, GeometryMesh);
        roundtrip!(volume, GeometryVolume);
    }

    #[test]
    fn runtime_envelope_roundtrips_and_rejects_another_type_path() {
        let value = GeometryValue::Points(GeometryPoints {
            attributes: attributes(vec![Vec3::ZERO]),
        });
        let raw = value.to_raw_value().unwrap();
        assert_eq!(GeometryValue::from_raw_value(&raw), Ok(value));

        let wrong_type = RawValue {
            type_path: "another::Value".into(),
            bytes:     raw.bytes,
        };
        assert!(GeometryValue::from_raw_value(&wrong_type).is_err());
    }

    #[test]
    fn malformed_mesh_topology_reports_errors_without_indexing_it() {
        let mesh = GeometryMesh {
            face_offsets:          vec![0, 99],
            corner_vertex_indices: vec![4],
            attributes:            attributes(vec![Vec3::ZERO]),
        };
        let errors = mesh.validate().unwrap_err();
        assert!(
            errors
                .iter()
                .any(|error| matches!(error, GeometryValidationError::InvalidOffsets { .. }))
        );
        assert!(
            errors
                .iter()
                .any(|error| matches!(error, GeometryValidationError::InvalidVertexIndex { .. }))
        );
    }
}
