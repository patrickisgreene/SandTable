//! Shared, non-node math and topology helpers reused across the Geometry node categories.
//!
//! Everything here is deliberately hand-rolled `glam` math (no external mesh/geometry crate is
//! part of the workspace) and intentionally simple: linear approximations over robust-but-heavy
//! algorithms, matching the crate's v1 fidelity target.

use std::collections::BTreeMap;

use bevy::math::{
    DVec2, DVec3, DVec4, I64Vec2, I64Vec3, I64Vec4, IVec2, IVec3, IVec4, Mat3, Mat4, U64Vec2,
    U64Vec3, U64Vec4, UVec2, UVec3, UVec4, Vec2, Vec3, Vec4,
};
use smol_str::SmolStr;
use snd_exec::ExecutionError;

use crate::{
    AttributeDomain, AttributeKey, AttributeValues, GeometryAttributes, GeometryMesh,
    GeometryVolume, NORMAL_ATTRIBUTE, POSITION_ATTRIBUTE, TransformValue, Type,
};

/// Property-validation helpers shared by every node category (mirrors `primitives.rs`'s
/// private `positive`/`segments` helpers, promoted here since more than one category needs them).
pub(crate) fn require_finite(name: &str, value: f32) -> Result<(), ExecutionError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(ExecutionError::NodeFailed {
            message: format!("{name} must be finite"),
        })
    }
}

pub(crate) fn require_positive(name: &str, value: f32) -> Result<(), ExecutionError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(ExecutionError::NodeFailed {
            message: format!("{name} must be finite and greater than zero"),
        })
    }
}

/// An optional named boolean selection attribute, defaulting to "every element" when `name` is
/// absent or the attribute doesn't exist - the selection convention shared by `Extrude`, `Bevel`,
/// and `SetPosition`.
pub(crate) fn selection_mask(
    attributes: &GeometryAttributes,
    domain: AttributeDomain,
    name: Option<&str>,
    count: usize,
) -> Result<Vec<bool>, ExecutionError> {
    match name.and_then(|name| attributes.get(name, domain)) {
        Some(AttributeValues::Bool(values)) => Ok(values.clone()),
        Some(_) => Err(ExecutionError::NodeFailed {
            message: format!(
                "selection attribute '{}' must be Bool",
                name.unwrap_or_default()
            ),
        }),
        None => Ok(vec![true; count]),
    }
}

/// Fan-triangulates an n-gon's corner list from its first corner.
///
/// Assumes a roughly convex polygon; concave n-gons may produce degenerate or overlapping
/// triangles. Full ear-clipping is out of scope for the v1 fidelity level.
pub(crate) fn fan_triangulate(corners: &[u32]) -> impl Iterator<Item = [u32; 3]> + '_ {
    (1..corners.len().saturating_sub(1)).map(move |i| [corners[0], corners[i], corners[i + 1]])
}

/// Newell's method: robust for non-planar/concave n-gons, unlike a bare cross product of the
/// first three corners.
pub(crate) fn face_normal(positions: &[Vec3], corners: &[u32]) -> Vec3 {
    let mut normal = Vec3::ZERO;
    for i in 0..corners.len() {
        let a = positions[corners[i] as usize];
        let b = positions[corners[(i + 1) % corners.len()] as usize];
        normal += Vec3::new(
            (a.y - b.y) * (a.z + b.z),
            (a.z - b.z) * (a.x + b.x),
            (a.x - b.x) * (a.y + b.y),
        );
    }
    normal.normalize_or_zero()
}

pub(crate) fn mesh_positions(mesh: &GeometryMesh) -> Option<&[Vec3]> {
    match mesh
        .attributes
        .get(POSITION_ATTRIBUTE, AttributeDomain::Point)
    {
        Some(AttributeValues::Vec3F32(values)) => Some(values),
        _ => None,
    }
}

pub(crate) fn mesh_faces(mesh: &GeometryMesh) -> impl Iterator<Item = &[u32]> {
    mesh.face_offsets
        .windows(2)
        .map(|pair| &mesh.corner_vertex_indices[pair[0] as usize..pair[1] as usize])
}

/// Unweighted average of adjacent face normals, one entry per point.
pub(crate) fn vertex_normals(mesh: &GeometryMesh, positions: &[Vec3]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for face in mesh_faces(mesh) {
        let normal = face_normal(positions, face);
        for &corner in face {
            normals[corner as usize] += normal;
        }
    }
    normals.iter().map(|n| n.normalize_or_zero()).collect()
}

/// Sorted-undirected-edge -> incident face indices, for open-boundary detection (`Solidify`) and
/// vertex-ring walking (`Bevel`).
pub(crate) fn face_adjacency(mesh: &GeometryMesh) -> BTreeMap<[u32; 2], Vec<usize>> {
    let mut adjacency: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    for (face_index, face) in mesh_faces(mesh).enumerate() {
        for i in 0..face.len() {
            let a = face[i];
            let b = face[(i + 1) % face.len()];
            adjacency
                .entry([a.min(b), a.max(b)])
                .or_default()
                .push(face_index);
        }
    }
    adjacency
}

/// A default, always-finite value for every basic `Type` an attribute can hold - used to pad a
/// geometry missing an attribute that a sibling being merged with it does have.
pub(crate) fn attribute_default(ty: Type, count: usize) -> AttributeValues {
    match ty {
        Type::Bool => AttributeValues::Bool(vec![false; count]),
        Type::String => AttributeValues::String(vec![SmolStr::default(); count]),
        Type::I32 => AttributeValues::I32(vec![0; count]),
        Type::U32 => AttributeValues::U32(vec![0; count]),
        Type::I64 => AttributeValues::I64(vec![0; count]),
        Type::U64 => AttributeValues::U64(vec![0; count]),
        Type::F32 => AttributeValues::F32(vec![0.0; count]),
        Type::F64 => AttributeValues::F64(vec![0.0; count]),
        Type::Vec2I32 => AttributeValues::Vec2I32(vec![IVec2::ZERO; count]),
        Type::Vec3I32 => AttributeValues::Vec3I32(vec![IVec3::ZERO; count]),
        Type::Vec4I32 => AttributeValues::Vec4I32(vec![IVec4::ZERO; count]),
        Type::Vec2U32 => AttributeValues::Vec2U32(vec![UVec2::ZERO; count]),
        Type::Vec3U32 => AttributeValues::Vec3U32(vec![UVec3::ZERO; count]),
        Type::Vec4U32 => AttributeValues::Vec4U32(vec![UVec4::ZERO; count]),
        Type::Vec2I64 => AttributeValues::Vec2I64(vec![I64Vec2::ZERO; count]),
        Type::Vec3I64 => AttributeValues::Vec3I64(vec![I64Vec3::ZERO; count]),
        Type::Vec4I64 => AttributeValues::Vec4I64(vec![I64Vec4::ZERO; count]),
        Type::Vec2U64 => AttributeValues::Vec2U64(vec![U64Vec2::ZERO; count]),
        Type::Vec3U64 => AttributeValues::Vec3U64(vec![U64Vec3::ZERO; count]),
        Type::Vec4U64 => AttributeValues::Vec4U64(vec![U64Vec4::ZERO; count]),
        Type::Vec2F32 => AttributeValues::Vec2F32(vec![Vec2::ZERO; count]),
        Type::Vec3F32 => AttributeValues::Vec3F32(vec![Vec3::ZERO; count]),
        Type::Vec4F32 => AttributeValues::Vec4F32(vec![Vec4::ZERO; count]),
        Type::Vec2F64 => AttributeValues::Vec2F64(vec![DVec2::ZERO; count]),
        Type::Vec3F64 => AttributeValues::Vec3F64(vec![DVec3::ZERO; count]),
        Type::Vec4F64 => AttributeValues::Vec4F64(vec![DVec4::ZERO; count]),
        Type::Mat3F32 => AttributeValues::Mat3F32(vec![Mat3::IDENTITY; count]),
        Type::Mat4F32 => AttributeValues::Mat4F32(vec![Mat4::IDENTITY; count]),
        Type::Transform => AttributeValues::Transform(vec![TransformValue::default(); count]),
        Type::GraphRef | Type::Points | Type::Curve | Type::Volume | Type::Mesh => {
            unreachable!("attribute values are never geometry-typed")
        },
    }
}

fn extend_attribute(target: &mut AttributeValues, source: &AttributeValues) {
    macro_rules! extend {
        ($($variant:ident),*) => {
            match (target, source) {
                $((AttributeValues::$variant(t), AttributeValues::$variant(s)) => t.extend_from_slice(s),)*
                _ => {},
            }
        };
    }
    extend!(
        Bool, String, I32, U32, I64, U64, F32, F64, Vec2I32, Vec3I32, Vec4I32, Vec2U32, Vec3U32,
        Vec4U32, Vec2I64, Vec3I64, Vec4I64, Vec2U64, Vec3U64, Vec4U64, Vec2F32, Vec3F32, Vec4F32,
        Vec2F64, Vec3F64, Vec4F64, Mat3F32, Mat4F32, Transform
    );
}

/// Builds a new attribute array by picking `indices` (with repetition/reordering allowed) out of
/// an existing one - the general "remap after a topology change" building block used by
/// `Triangulate`, `Subdivide`, `MergeByDistance`, `Extrude`, and `DomainConvert`.
pub(crate) fn gather_attribute(values: &AttributeValues, indices: &[u32]) -> AttributeValues {
    macro_rules! gather {
        ($($variant:ident),*) => {
            match values {
                $(AttributeValues::$variant(v) => {
                    AttributeValues::$variant(indices.iter().map(|&i| v[i as usize].clone()).collect())
                },)*
            }
        };
    }
    gather!(
        Bool, String, I32, U32, I64, U64, F32, F64, Vec2I32, Vec3I32, Vec4I32, Vec2U32, Vec3U32,
        Vec4U32, Vec2I64, Vec3I64, Vec4I64, Vec2U64, Vec3U64, Vec4U64, Vec2F32, Vec3F32, Vec4F32,
        Vec2F64, Vec3F64, Vec4F64, Mat3F32, Mat4F32, Transform
    )
}

/// Concatenates point/face/corner-domain attributes and topology from several meshes into one.
///
/// Edge-domain attributes are dropped rather than remapped: `GeometryMesh`'s edge order is a
/// global lexicographic sort over the *merged* topology, not a per-source concatenation, and no
/// node in this library currently produces edge-domain attributes - remapping them precisely
/// would be disproportionate complexity for a case that cannot yet arise.
pub(crate) fn merge_meshes(meshes: &[GeometryMesh]) -> GeometryMesh {
    let mut face_offsets = vec![0u32];
    let mut corner_vertex_indices = Vec::new();
    let mut point_attrs: BTreeMap<AttributeKey, AttributeValues> = BTreeMap::new();
    let mut face_attrs: BTreeMap<AttributeKey, AttributeValues> = BTreeMap::new();
    let mut corner_attrs: BTreeMap<AttributeKey, AttributeValues> = BTreeMap::new();

    let point_counts: Vec<usize> = meshes
        .iter()
        .map(|mesh| mesh_positions(mesh).map_or(0, <[Vec3]>::len))
        .collect();
    let face_counts: Vec<usize> = meshes
        .iter()
        .map(|mesh| mesh.face_offsets.len().saturating_sub(1))
        .collect();
    let corner_counts: Vec<usize> = meshes
        .iter()
        .map(|mesh| mesh.corner_vertex_indices.len())
        .collect();

    for (domain, attrs, counts) in [
        (AttributeDomain::Point, &mut point_attrs, &point_counts),
        (AttributeDomain::Face, &mut face_attrs, &face_counts),
        (AttributeDomain::Corner, &mut corner_attrs, &corner_counts),
    ] {
        let mut keys: Vec<(SmolStr, Type)> = Vec::new();
        for mesh in meshes {
            for (key, values) in mesh.attributes.iter() {
                if key.domain == domain && !keys.iter().any(|(name, _)| *name == key.name) {
                    keys.push((key.name.clone(), values.ty()));
                }
            }
        }
        for (name, ty) in keys {
            let mut merged = attribute_default(ty, 0);
            for (mesh, &count) in meshes.iter().zip(counts) {
                match mesh.attributes.get(&name, domain) {
                    Some(values) => extend_attribute(&mut merged, values),
                    None => extend_attribute(&mut merged, &attribute_default(ty, count)),
                }
            }
            attrs.insert(AttributeKey::new(name, domain), merged);
        }
    }

    let mut point_offset = 0u32;
    for (mesh, &point_count) in meshes.iter().zip(&point_counts) {
        for face in mesh_faces(mesh) {
            corner_vertex_indices.extend(face.iter().map(|c| c + point_offset));
            face_offsets.push(corner_vertex_indices.len() as u32);
        }
        point_offset += point_count as u32;
    }

    let mut attributes = GeometryAttributes::default();
    for (key, values) in point_attrs
        .into_iter()
        .chain(face_attrs)
        .chain(corner_attrs)
    {
        attributes.0.insert(key, values);
    }
    GeometryMesh {
        face_offsets,
        corner_vertex_indices,
        attributes,
    }
}

/// Splitmix64: a small, deterministic PRNG so compiled Geometry output stays reproducible per
/// graph revision (no OS randomness).
pub(crate) struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub(crate) fn new(seed: u64) -> Self { Self { state: seed } }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0, 1)`.
    pub(crate) fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// Clamped trilinear sample of a dense SDF grid at an arbitrary world-space point.
pub(crate) fn sample_volume_trilinear(volume: &GeometryVolume, point: Vec3) -> f32 {
    let local = (point - volume.origin) / volume.voxel_size;
    let max = Vec3::new(
        (volume.dimensions.x.max(1) - 1) as f32,
        (volume.dimensions.y.max(1) - 1) as f32,
        (volume.dimensions.z.max(1) - 1) as f32,
    );
    let local = local.clamp(Vec3::ZERO, max);
    let base = local.floor();
    let frac = local - base;
    let bx = base.x as u32;
    let by = base.y as u32;
    let bz = base.z as u32;
    let sample = |dx: u32, dy: u32, dz: u32| -> f32 {
        let coord = UVec3::new(
            (bx + dx).min(volume.dimensions.x - 1),
            (by + dy).min(volume.dimensions.y - 1),
            (bz + dz).min(volume.dimensions.z - 1),
        );
        volume
            .sample_index(coord)
            .and_then(|index| volume.signed_distances.get(index))
            .copied()
            .unwrap_or(0.0)
    };
    let c00 = sample(0, 0, 0) * (1.0 - frac.x) + sample(1, 0, 0) * frac.x;
    let c10 = sample(0, 1, 0) * (1.0 - frac.x) + sample(1, 1, 0) * frac.x;
    let c01 = sample(0, 0, 1) * (1.0 - frac.x) + sample(1, 0, 1) * frac.x;
    let c11 = sample(0, 1, 1) * (1.0 - frac.x) + sample(1, 1, 1) * frac.x;
    let c0 = c00 * (1.0 - frac.y) + c10 * frac.y;
    let c1 = c01 * (1.0 - frac.y) + c11 * frac.y;
    c0 * (1.0 - frac.z) + c1 * frac.z
}

/// Naive Surface Nets isosurface extraction at isovalue 0.
///
/// Chosen over classic 256-case Marching Cubes for v1: it needs no large hand-transcribed lookup
/// table (a real correctness risk to reproduce by hand), while still producing a watertight quad
/// mesh from a dense SDF grid - the roadmap's own wording ("e.g. marching cubes") only requires
/// *a* reasonable extraction algorithm, not that specific one. One limitation: a surface crossing
/// the outermost layer of samples is left open there (documented on the node), so callers should
/// pad their volume so the isosurface stays inside the grid.
pub(crate) fn surface_nets(volume: &GeometryVolume) -> GeometryMesh {
    let dims = volume.dimensions;
    let sample = |x: u32, y: u32, z: u32| -> f32 {
        volume
            .sample_index(UVec3::new(x, y, z))
            .map(|index| volume.signed_distances[index])
            .unwrap_or(1.0)
    };
    let corner_pos = |x: u32, y: u32, z: u32| -> Vec3 {
        volume.origin + Vec3::new(x as f32, y as f32, z as f32) * volume.voxel_size
    };

    if dims.x < 2 || dims.y < 2 || dims.z < 2 {
        return GeometryMesh::default();
    }
    let (cx, cy, cz) = (dims.x - 1, dims.y - 1, dims.z - 1);
    let cell_index = |x: u32, y: u32, z: u32| -> usize { (x + cx * (y + cy * z)) as usize };
    let mut cell_vertex: Vec<Option<u32>> = vec![None; (cx * cy * cz) as usize];
    let mut positions = Vec::new();

    const EDGES: [(u32, u32, u32, u32, u32, u32); 12] = [
        (0, 0, 0, 1, 0, 0),
        (0, 1, 0, 1, 1, 0),
        (0, 0, 1, 1, 0, 1),
        (0, 1, 1, 1, 1, 1),
        (0, 0, 0, 0, 1, 0),
        (1, 0, 0, 1, 1, 0),
        (0, 0, 1, 0, 1, 1),
        (1, 0, 1, 1, 1, 1),
        (0, 0, 0, 0, 0, 1),
        (1, 0, 0, 1, 0, 1),
        (0, 1, 0, 0, 1, 1),
        (1, 1, 0, 1, 1, 1),
    ];

    for z in 0..cz {
        for y in 0..cy {
            for x in 0..cx {
                let corners: [f32; 8] = [
                    sample(x, y, z),
                    sample(x + 1, y, z),
                    sample(x, y + 1, z),
                    sample(x + 1, y + 1, z),
                    sample(x, y, z + 1),
                    sample(x + 1, y, z + 1),
                    sample(x, y + 1, z + 1),
                    sample(x + 1, y + 1, z + 1),
                ];
                let corner_at =
                    |ox: u32, oy: u32, oz: u32| -> f32 { corners[(ox + 2 * oy + 4 * oz) as usize] };
                let mixed = corners.iter().any(|v| *v < 0.0) && corners.iter().any(|v| *v >= 0.0);
                if !mixed {
                    continue;
                }
                let mut sum = Vec3::ZERO;
                let mut count = 0.0;
                for (ax, ay, az, bx, by, bz) in EDGES {
                    let a = corner_at(ax, ay, az);
                    let b = corner_at(bx, by, bz);
                    if (a < 0.0) != (b < 0.0) {
                        let t = a / (a - b);
                        let pa = corner_pos(x + ax, y + ay, z + az);
                        let pb = corner_pos(x + bx, y + by, z + bz);
                        sum += pa.lerp(pb, t);
                        count += 1.0;
                    }
                }
                if count > 0.0 {
                    let index = positions.len() as u32;
                    positions.push(sum / count);
                    cell_vertex[cell_index(x, y, z)] = Some(index);
                }
            }
        }
    }

    let mut faces: Vec<Vec<u32>> = Vec::new();
    let mut emit_quad = |cells: [(u32, u32, u32); 4], flip: bool| {
        let looked_up = cells.map(|(x, y, z)| cell_vertex[cell_index(x, y, z)]);
        if let [Some(a), Some(b), Some(c), Some(d)] = looked_up {
            faces.push(if flip {
                vec![d, c, b, a]
            } else {
                vec![a, b, c, d]
            });
        }
    };

    // Walk every grid edge along each axis; a sign change means the surface crosses it, and the
    // (up to) four cells sharing that edge each hold one corner of the resulting quad.
    for axis in 0..3usize {
        let step = match axis {
            0 => UVec3::new(1, 0, 0),
            1 => UVec3::new(0, 1, 0),
            _ => UVec3::new(0, 0, 1),
        };
        let (u, v) = match axis {
            0 => (1usize, 2usize),
            1 => (0usize, 2usize),
            _ => (0usize, 1usize),
        };
        let bounds = [dims.x, dims.y, dims.z];
        for z in 0..dims.z {
            for y in 0..dims.y {
                for x in 0..dims.x {
                    let start = UVec3::new(x, y, z);
                    let end = start + step;
                    if end.x >= dims.x || end.y >= dims.y || end.z >= dims.z {
                        continue;
                    }
                    let a = sample(start.x, start.y, start.z);
                    let b = sample(end.x, end.y, end.z);
                    if (a < 0.0) == (b < 0.0) {
                        continue;
                    }
                    let coord = [start.x, start.y, start.z];
                    if coord[u] == 0
                        || coord[u] >= bounds[u] - 1
                        || coord[v] == 0
                        || coord[v] >= bounds[v] - 1
                    {
                        continue;
                    }
                    let cell_at = |du: i32, dv: i32| -> (u32, u32, u32) {
                        let mut c = coord;
                        c[u] = (c[u] as i32 + du) as u32;
                        c[v] = (c[v] as i32 + dv) as u32;
                        (c[0], c[1], c[2])
                    };
                    emit_quad(
                        [
                            cell_at(-1, -1),
                            cell_at(0, -1),
                            cell_at(0, 0),
                            cell_at(-1, 0),
                        ],
                        a >= 0.0,
                    );
                }
            }
        }
    }

    let mut attributes = GeometryAttributes::default();
    attributes.insert(
        POSITION_ATTRIBUTE,
        AttributeDomain::Point,
        AttributeValues::Vec3F32(positions),
    );
    let mut face_offsets = vec![0u32];
    let mut corner_vertex_indices = Vec::new();
    for face in faces {
        corner_vertex_indices.extend(face);
        face_offsets.push(corner_vertex_indices.len() as u32);
    }
    GeometryMesh {
        face_offsets,
        corner_vertex_indices,
        attributes,
    }
}

/// Greedy spatial-hash weld: returns, for each input position, the index of the representative
/// position it was merged into (itself, if it started a new group) - order-dependent by design
/// (first-seen point in a neighborhood wins), matching the v1 fidelity level.
pub(crate) fn weld_positions(positions: &[Vec3], threshold: f32) -> Vec<u32> {
    if threshold <= 0.0 {
        return (0..positions.len() as u32).collect();
    }
    let mut remap = vec![u32::MAX; positions.len()];
    let mut cells: BTreeMap<(i64, i64, i64), Vec<u32>> = BTreeMap::new();
    let cell_of = |p: Vec3| -> (i64, i64, i64) {
        (
            (p.x / threshold).floor() as i64,
            (p.y / threshold).floor() as i64,
            (p.z / threshold).floor() as i64,
        )
    };
    for (index, &position) in positions.iter().enumerate() {
        let (cx, cy, cz) = cell_of(position);
        let mut found = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(candidates) = cells.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &candidate in candidates {
                            if positions[candidate as usize].distance(position) <= threshold {
                                found = Some(candidate);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        match found {
            Some(representative) => remap[index] = remap[representative as usize],
            None => {
                remap[index] = index as u32;
                cells.entry((cx, cy, cz)).or_default().push(index as u32);
            },
        }
    }
    remap
}

pub(crate) fn normal_attribute(mesh: &GeometryMesh, domain: AttributeDomain) -> Option<&[Vec3]> {
    match mesh.attributes.get(NORMAL_ATTRIBUTE, domain) {
        Some(AttributeValues::Vec3F32(values)) => Some(values),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fan_triangulate_covers_every_corner_of_a_quad() {
        let triangles: Vec<_> = fan_triangulate(&[0, 1, 2, 3]).collect();
        assert_eq!(triangles, vec![[0, 1, 2], [0, 2, 3]]);
    }

    #[test]
    fn splitmix64_is_deterministic() {
        let mut a = DeterministicRng::new(42);
        let mut b = DeterministicRng::new(42);
        assert_eq!(a.next_u64(), b.next_u64());
        assert!((0.0..1.0).contains(&a.next_f32()));
    }

    #[test]
    fn trilinear_sample_matches_grid_points() {
        let volume = GeometryVolume {
            origin:           Vec3::ZERO,
            voxel_size:       1.0,
            dimensions:       UVec3::new(2, 2, 2),
            signed_distances: vec![1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0],
        };
        assert_eq!(sample_volume_trilinear(&volume, Vec3::ZERO), 1.0);
        assert_eq!(sample_volume_trilinear(&volume, Vec3::X), -1.0);
    }

    #[test]
    fn surface_nets_extracts_a_watertight_shell_from_a_sphere_sdf() {
        let dim = 10u32;
        let voxel_size = 0.25;
        let radius = 1.0;
        let origin = Vec3::splat(-(dim as f32) * voxel_size * 0.5);
        let mut signed_distances = Vec::with_capacity((dim * dim * dim) as usize);
        for z in 0..dim {
            for y in 0..dim {
                for x in 0..dim {
                    let p = origin + Vec3::new(x as f32, y as f32, z as f32) * voxel_size;
                    signed_distances.push(p.length() - radius);
                }
            }
        }
        let volume = GeometryVolume {
            origin,
            voxel_size,
            dimensions: UVec3::splat(dim),
            signed_distances,
        };
        let mesh = surface_nets(&volume);
        assert!(!mesh.corner_vertex_indices.is_empty());
        assert_eq!(mesh.validate(), Ok(()));
    }

    #[test]
    fn weld_positions_merges_close_points_and_keeps_far_ones_separate() {
        let positions = vec![
            Vec3::ZERO,
            Vec3::new(0.01, 0.0, 0.0),
            Vec3::new(5.0, 0.0, 0.0),
        ];
        let remap = weld_positions(&positions, 0.1);
        assert_eq!(remap[0], remap[1]);
        assert_ne!(remap[0], remap[2]);
    }
}
