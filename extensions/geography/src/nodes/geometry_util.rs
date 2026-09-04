//! Geometry-family classification and coordinate-flattening helpers shared by the construction,
//! fields, and topology node files.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_exec::ExecutionError;

use crate::{Coordinate, FieldKind, GeoFeature};

/// The homogeneous family `ExtractGeometry` normalizes mixed input down to.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub enum GeometryFamily {
    #[default]
    Point,
    Line,
    Polygon,
}

impl GeometryFamily {
    pub fn matches(self, geometry: &crate::GeoGeometry) -> bool {
        use crate::GeoGeometry::*;
        matches!(
            (self, geometry),
            (Self::Point, Point(_) | MultiPoint(_))
                | (Self::Line, LineString(_) | MultiLineString(_))
                | (Self::Polygon, Polygon(_) | MultiPolygon(_))
        )
    }
}

pub(crate) fn geometry_family_name(geometry: &crate::GeoGeometry) -> &'static str {
    use crate::GeoGeometry::*;
    match geometry {
        Point(_) => "Point",
        MultiPoint(_) => "MultiPoint",
        LineString(_) => "LineString",
        MultiLineString(_) => "MultiLineString",
        Polygon(_) => "Polygon",
        MultiPolygon(_) => "MultiPolygon",
        GeometryCollection(_) => "GeometryCollection",
    }
}

/// Appends every coordinate reachable from `geometry`, recursing through `GeometryCollection`.
pub(crate) fn flatten_coordinates(geometry: &crate::GeoGeometry, out: &mut Vec<Coordinate>) {
    use crate::GeoGeometry::*;
    match geometry {
        Point(value) => out.push(*value),
        MultiPoint(values) | LineString(values) => out.extend(values.iter().copied()),
        MultiLineString(rings) | Polygon(rings) => out.extend(rings.iter().flatten().copied()),
        MultiPolygon(polygons) => out.extend(polygons.iter().flatten().flatten().copied()),
        GeometryCollection(members) => {
            for member in members {
                flatten_coordinates(member, out);
            }
        },
    }
}

/// Splits a `Multi*`/`GeometryCollection` value into one geometry per single-part component,
/// recursing through nested collections. A non-multipart geometry returns itself unchanged.
pub(crate) fn explode_parts(geometry: &crate::GeoGeometry) -> Vec<crate::GeoGeometry> {
    use crate::GeoGeometry::*;
    match geometry {
        Point(_) | LineString(_) | Polygon(_) => vec![geometry.clone()],
        MultiPoint(values) => values.iter().copied().map(Point).collect(),
        MultiLineString(lines) => lines.iter().cloned().map(LineString).collect(),
        MultiPolygon(polygons) => polygons.iter().cloned().map(Polygon).collect(),
        GeometryCollection(members) => members.iter().flat_map(explode_parts).collect(),
    }
}

/// A linear ring is closed when it has at least 4 coordinates and its first and last coincide.
pub(crate) fn ring_is_closed(ring: &[Coordinate]) -> bool {
    ring.len() >= 4
        && ring.first().zip(ring.last()).is_some_and(|(first, last)| {
            first.x == last.x && first.y == last.y && first.z == last.z
        })
}

pub(crate) fn finite_coordinate(coordinate: &Coordinate) -> bool {
    coordinate.x.is_finite() && coordinate.y.is_finite() && coordinate.z.is_none_or(f64::is_finite)
}

/// The column-union rule shared by `MergeDatasets`/`AddFeatures`/`Overlay`/`SpatialJoin`: a
/// property name is free to be absent on some features (read back as `Null`), but the same name
/// must never carry two different non-null concrete kinds across the combined feature set.
pub(crate) fn check_column_kinds<'a>(
    features: impl IntoIterator<Item = &'a GeoFeature>,
) -> Result<(), ExecutionError> {
    let mut kinds: BTreeMap<SmolStr, FieldKind> = BTreeMap::new();
    for feature in features {
        for (name, value) in &feature.properties {
            let Some(kind) = FieldKind::of(value) else {
                continue;
            };
            match kinds.get(name) {
                None => {
                    kinds.insert(name.clone(), kind);
                },
                Some(existing) if *existing != kind => {
                    return Err(ExecutionError::NodeFailed {
                        message: format!(
                            "column '{name}' has conflicting kinds {existing:?} and {kind:?}"
                        ),
                    });
                },
                _ => {},
            }
        }
    }
    Ok(())
}
