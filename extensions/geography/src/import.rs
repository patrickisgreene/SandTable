use std::{
    fs,
    path::{Path, PathBuf},
};

use geojson::{Feature, GeoJson, Geometry, GeometryValue as GeoJsonGeometryValue, Position};
use shapefile::{PolygonRing, Shape};
use smol_str::SmolStr;

use crate::{
    Coordinate, Crs, FieldValue, GeoFeature, GeoGeometry, GridTransform, RasterBand, RasterLayer,
    RasterSamples, VectorDataset, WorkspacePathError, resolve_workspace_path,
};

#[derive(Debug, derive_more::Display, derive_more::Error)]
pub enum ImportError {
    #[display("source path is outside the workspace")]
    OutsideWorkspace,
    #[display("source file does not exist")]
    Missing,
    #[display("{message}")]
    Invalid { message: String },
}

impl From<WorkspacePathError> for ImportError {
    fn from(value: WorkspacePathError) -> Self {
        match value {
            WorkspacePathError::OutsideWorkspace => Self::OutsideWorkspace,
            WorkspacePathError::Missing => Self::Missing,
            WorkspacePathError::Io(message) => Self::Invalid { message },
        }
    }
}

fn invalid(message: impl Into<String>) -> ImportError {
    ImportError::Invalid {
        message: message.into(),
    }
}

pub fn read_geojson(root: &Path, relative: &Path) -> Result<VectorDataset, ImportError> {
    let path = resolve_workspace_path(root, relative)?;
    let source = fs::read_to_string(&path)
        .map_err(|error| invalid(format!("could not read {}: {error}", path.display())))?;
    let document = source
        .parse::<GeoJson>()
        .map_err(|error| invalid(format!("malformed GeoJSON: {error}")))?;
    let features = match document {
        GeoJson::FeatureCollection(collection) => collection.features,
        GeoJson::Feature(feature) => vec![feature],
        GeoJson::Geometry(geometry) => vec![Feature::from(geometry)],
    };
    features
        .into_iter()
        .enumerate()
        .map(|(index, feature)| {
            Ok(GeoFeature {
                id:         index as u64,
                geometry:   feature
                    .geometry
                    .as_ref()
                    .map(convert_geojson_geometry)
                    .transpose()?,
                properties: feature
                    .properties
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(name, value)| Ok((name.into(), json_field(value)?)))
                    .collect::<Result<_, ImportError>>()?,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|features| VectorDataset {
            crs: Crs::Unknown,
            features,
        })
}

pub fn geojson_sources(root: &Path, relative: &Path) -> Result<Vec<PathBuf>, ImportError> {
    Ok(vec![resolve_workspace_path(root, relative)?])
}

fn json_field(value: serde_json::Value) -> Result<FieldValue, ImportError> {
    Ok(match value {
        serde_json::Value::Null => FieldValue::Null,
        serde_json::Value::Bool(value) => FieldValue::Bool(value),
        serde_json::Value::Number(value) if value.is_i64() => {
            FieldValue::I64(value.as_i64().unwrap())
        },
        serde_json::Value::Number(value) if value.is_u64() => {
            let value = value.as_u64().unwrap();
            FieldValue::I64(i64::try_from(value).map_err(|_| {
                invalid("GeoJSON integer exceeds the supported signed 64-bit range")
            })?)
        },
        serde_json::Value::Number(value) => FieldValue::F64(
            value
                .as_f64()
                .ok_or_else(|| invalid("GeoJSON number cannot be represented as f64"))?,
        ),
        serde_json::Value::String(value) => FieldValue::Text(value.into()),
        value @ (serde_json::Value::Array(_) | serde_json::Value::Object(_)) => FieldValue::Json(
            serde_json::to_string(&value).map_err(|error| invalid(error.to_string()))?,
        ),
    })
}

fn coordinate(position: &Position) -> Result<Coordinate, ImportError> {
    let values = position.as_slice();
    if !(2..=3).contains(&values.len()) || values.iter().any(|value| !value.is_finite()) {
        return Err(invalid(
            "coordinates require finite X/Y and optional Z values",
        ));
    }
    Ok(Coordinate {
        x: values[0],
        y: values[1],
        z: values.get(2).copied(),
    })
}

fn coordinates(values: &[Position]) -> Result<Vec<Coordinate>, ImportError> {
    values.iter().map(|value| coordinate(value)).collect()
}

fn convert_geojson_geometry(geometry: &Geometry) -> Result<GeoGeometry, ImportError> {
    Ok(match &geometry.value {
        GeoJsonGeometryValue::Point { coordinates: value } => {
            GeoGeometry::Point(coordinate(value)?)
        },
        GeoJsonGeometryValue::MultiPoint { coordinates: value } => {
            GeoGeometry::MultiPoint(coordinates(value)?)
        },
        GeoJsonGeometryValue::LineString { coordinates: value } => {
            GeoGeometry::LineString(coordinates(value)?)
        },
        GeoJsonGeometryValue::MultiLineString { coordinates: value } => {
            GeoGeometry::MultiLineString(
                value
                    .iter()
                    .map(|line| coordinates(line))
                    .collect::<Result<_, _>>()?,
            )
        },
        GeoJsonGeometryValue::Polygon { coordinates: value } => GeoGeometry::Polygon(
            value
                .iter()
                .map(|ring| coordinates(ring))
                .collect::<Result<_, _>>()?,
        ),
        GeoJsonGeometryValue::MultiPolygon { coordinates: value } => GeoGeometry::MultiPolygon(
            value
                .iter()
                .map(|polygon| polygon.iter().map(|ring| coordinates(ring)).collect())
                .collect::<Result<_, _>>()?,
        ),
        GeoJsonGeometryValue::GeometryCollection { geometries: value } => {
            GeoGeometry::GeometryCollection(
                value
                    .iter()
                    .map(convert_geojson_geometry)
                    .collect::<Result<_, _>>()?,
            )
        },
    })
}

/// Returns every sidecar consumed by [`read_shapefile`], for dependency fingerprinting.
pub fn shapefile_sources(root: &Path, relative: &Path) -> Result<Vec<PathBuf>, ImportError> {
    let shp = resolve_workspace_path(root, relative)?;
    if !shp
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("shp"))
    {
        return Err(invalid("Shapefile source must have a .shp extension"));
    }
    let mut sources = vec![shp.clone()];
    for extension in ["shx", "dbf"] {
        let Some(path) = sidecar(root, &shp, extension)? else {
            return Err(invalid(format!(
                "required .{extension} sidecar is missing for {}",
                shp.display()
            )));
        };
        sources.push(path);
    }
    for extension in ["prj", "cpg"] {
        if let Some(path) = sidecar(root, &shp, extension)? {
            sources.push(path);
        }
    }
    Ok(sources)
}

fn sidecar(root: &Path, shp: &Path, extension: &str) -> Result<Option<PathBuf>, ImportError> {
    let stem = shp
        .file_stem()
        .ok_or_else(|| invalid("Shapefile has no file stem"))?;
    let parent = shp
        .parent()
        .ok_or_else(|| invalid("Shapefile has no parent directory"))?;
    let candidate = fs::read_dir(parent)
        .map_err(|error| invalid(format!("could not inspect Shapefile sidecars: {error}")))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_stem() == Some(stem)
                && path
                    .extension()
                    .is_some_and(|value| value.eq_ignore_ascii_case(extension))
        });
    let Some(candidate) = candidate else {
        return Ok(None);
    };
    let canonical = candidate.canonicalize().map_err(|error| {
        invalid(format!(
            "could not resolve {}: {error}",
            candidate.display()
        ))
    })?;
    let root = root
        .canonicalize()
        .map_err(|error| invalid(error.to_string()))?;
    if !canonical.starts_with(root) {
        return Err(ImportError::OutsideWorkspace);
    }
    Ok(Some(canonical))
}

pub fn read_shapefile(root: &Path, relative: &Path) -> Result<VectorDataset, ImportError> {
    let sources = shapefile_sources(root, relative)?;
    let shp = &sources[0];
    let crs = sources
        .iter()
        .find(|path| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("prj"))
        })
        .map(fs::read_to_string)
        .transpose()
        .map_err(|error| invalid(format!("could not read PRJ: {error}")))?
        .filter(|wkt| !wkt.trim().is_empty())
        .map(Crs::Wkt)
        .unwrap_or_default();
    let mut reader = shapefile::Reader::from_path(shp)
        .map_err(|error| invalid(format!("could not open Shapefile: {error}")))?;
    let mut features = Vec::new();
    for (index, item) in reader.iter_shapes_and_records().enumerate() {
        let (shape, record) =
            item.map_err(|error| invalid(format!("Shapefile record {}: {error}", index + 1)))?;
        let geometry = shape_geometry(shape)?;
        let properties = record
            .into_iter()
            .map(|(name, value)| (SmolStr::from(name), dbf_field(value)))
            .collect();
        features.push(GeoFeature {
            id: index as u64,
            geometry,
            properties,
        });
    }
    Ok(VectorDataset { crs, features })
}

fn xy(x: f64, y: f64) -> Coordinate { Coordinate { x, y, z: None } }
fn xyz(x: f64, y: f64, z: f64) -> Coordinate { Coordinate { x, y, z: Some(z) } }

fn shape_geometry(shape: Shape) -> Result<Option<GeoGeometry>, ImportError> {
    Ok(Some(match shape {
        Shape::NullShape => return Ok(None),
        Shape::Point(p) => GeoGeometry::Point(xy(p.x, p.y)),
        Shape::PointM(p) => GeoGeometry::Point(xy(p.x, p.y)),
        Shape::PointZ(p) => GeoGeometry::Point(xyz(p.x, p.y, p.z)),
        Shape::Multipoint(p) => {
            GeoGeometry::MultiPoint(p.points().iter().map(|p| xy(p.x, p.y)).collect())
        },
        Shape::MultipointM(p) => {
            GeoGeometry::MultiPoint(p.points().iter().map(|p| xy(p.x, p.y)).collect())
        },
        Shape::MultipointZ(p) => {
            GeoGeometry::MultiPoint(p.points().iter().map(|p| xyz(p.x, p.y, p.z)).collect())
        },
        Shape::Polyline(p) => GeoGeometry::MultiLineString(
            p.parts()
                .iter()
                .map(|part| part.iter().map(|p| xy(p.x, p.y)).collect())
                .collect(),
        ),
        Shape::PolylineM(p) => GeoGeometry::MultiLineString(
            p.parts()
                .iter()
                .map(|part| part.iter().map(|p| xy(p.x, p.y)).collect())
                .collect(),
        ),
        Shape::PolylineZ(p) => GeoGeometry::MultiLineString(
            p.parts()
                .iter()
                .map(|part| part.iter().map(|p| xyz(p.x, p.y, p.z)).collect())
                .collect(),
        ),
        Shape::Polygon(p) => polygon_geometry(p.rings().iter().map(|ring| {
            (
                matches!(ring, PolygonRing::Outer(_)),
                ring.points().iter().map(|p| xy(p.x, p.y)).collect(),
            )
        })),
        Shape::PolygonM(p) => polygon_geometry(p.rings().iter().map(|ring| {
            (
                matches!(ring, PolygonRing::Outer(_)),
                ring.points().iter().map(|p| xy(p.x, p.y)).collect(),
            )
        })),
        Shape::PolygonZ(p) => polygon_geometry(p.rings().iter().map(|ring| {
            (
                matches!(ring, PolygonRing::Outer(_)),
                ring.points().iter().map(|p| xyz(p.x, p.y, p.z)).collect(),
            )
        })),
        Shape::Multipatch(_) => return Err(invalid("Shapefile MultiPatch geometry is outside v1")),
    }))
}

fn polygon_geometry(rings: impl IntoIterator<Item = (bool, Vec<Coordinate>)>) -> GeoGeometry {
    let mut polygons: Vec<Vec<Vec<Coordinate>>> = Vec::new();
    for (outer, ring) in rings {
        if outer || polygons.is_empty() {
            polygons.push(vec![ring]);
        } else {
            polygons.last_mut().unwrap().push(ring);
        }
    }
    if polygons.len() == 1 {
        GeoGeometry::Polygon(polygons.pop().unwrap())
    } else {
        GeoGeometry::MultiPolygon(polygons)
    }
}

fn dbf_field(value: shapefile::dbase::FieldValue) -> FieldValue {
    use shapefile::dbase::FieldValue as D;
    match value {
        D::Character(value) => value
            .map(|v| FieldValue::Text(v.into()))
            .unwrap_or(FieldValue::Null),
        D::Numeric(value) => value.map(FieldValue::F64).unwrap_or(FieldValue::Null),
        D::Logical(value) => value.map(FieldValue::Bool).unwrap_or(FieldValue::Null),
        D::Date(value) => value
            .map(|v| FieldValue::Date(v.to_string().into()))
            .unwrap_or(FieldValue::Null),
        D::Float(value) => value
            .map(|v| FieldValue::F64(v as f64))
            .unwrap_or(FieldValue::Null),
        D::Integer(value) => FieldValue::I64(value as i64),
        D::Currency(value) | D::Double(value) => FieldValue::F64(value),
        D::DateTime(value) => {
            let date = value.date();
            let time = value.time();
            FieldValue::Date(
                format!(
                    "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
                    date.year(),
                    date.month(),
                    date.day(),
                    time.hours(),
                    time.minutes(),
                    time.seconds()
                )
                .into(),
            )
        },
        D::Memo(value) => FieldValue::Text(value.into()),
    }
}

pub fn read_geotiff(root: &Path, relative: &Path) -> Result<RasterLayer, ImportError> {
    let path = resolve_workspace_path(root, relative)?;
    let file = geotiff_reader::GeoTiffFile::open(&path)
        .map_err(|error| invalid(format!("could not open GeoTIFF: {error}")))?;
    let transform = file
        .transform()
        .ok_or_else(|| invalid("GeoTIFF has no affine grid transform"))?;
    let ifd = file
        .tiff()
        .ifd(file.base_ifd_index())
        .map_err(|error| invalid(error.to_string()))?;
    let formats = ifd
        .sample_format()
        .map_err(|error| invalid(error.to_string()))?;
    let bits = ifd
        .bits_per_sample()
        .map_err(|error| invalid(error.to_string()))?;
    let default_format = *formats
        .first()
        .ok_or_else(|| invalid("GeoTIFF has no sample format"))?;
    let default_depth = *bits
        .first()
        .ok_or_else(|| invalid("GeoTIFF has no sample bit depth"))?;
    let no_data = file
        .nodata()
        .map(str::parse::<f64>)
        .transpose()
        .map_err(|_| invalid("GeoTIFF nodata value is not numeric"))?;
    let mut bands = Vec::with_capacity(file.band_count() as usize);
    for band in 0..file.band_count() as usize {
        let format = *formats.get(band).unwrap_or(&default_format);
        let depth = *bits.get(band).unwrap_or(&default_depth);
        let samples = match (format, depth) {
            (1, 8) => RasterSamples::U8(
                file.read_band::<u8>(band)
                    .map_err(|e| invalid(e.to_string()))?
                    .iter()
                    .copied()
                    .collect(),
            ),
            (1, 16) => RasterSamples::U16(
                file.read_band::<u16>(band)
                    .map_err(|e| invalid(e.to_string()))?
                    .iter()
                    .copied()
                    .collect(),
            ),
            (2, 16) => RasterSamples::I16(
                file.read_band::<i16>(band)
                    .map_err(|e| invalid(e.to_string()))?
                    .iter()
                    .copied()
                    .collect(),
            ),
            (3, 32) => RasterSamples::F32(
                file.read_band::<f32>(band)
                    .map_err(|e| invalid(e.to_string()))?
                    .iter()
                    .copied()
                    .collect(),
            ),
            (3, 64) => RasterSamples::F64(
                file.read_band::<f64>(band)
                    .map_err(|e| invalid(e.to_string()))?
                    .iter()
                    .copied()
                    .collect(),
            ),
            _ => {
                return Err(invalid(format!(
                    "unsupported GeoTIFF band type: sample format {format}, {depth} bits"
                )));
            },
        };
        bands.push(RasterBand {
            name: format!("Band {}", band + 1).into(),
            no_data,
            samples,
        });
    }
    Ok(RasterLayer {
        crs: file.epsg().map(Crs::Epsg).unwrap_or_default(),
        width: file.width(),
        height: file.height(),
        transform: GridTransform {
            origin:     bevy::math::DVec2::new(transform.origin_x, transform.origin_y),
            pixel_size: bevy::math::DVec2::new(transform.pixel_width, transform.pixel_height),
            rotation:   bevy::math::DVec2::new(transform.skew_x, transform.skew_y),
        },
        bands,
    })
}

pub fn geotiff_sources(root: &Path, relative: &Path) -> Result<Vec<PathBuf>, ImportError> {
    Ok(vec![resolve_workspace_path(root, relative)?])
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn workspace() -> PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("snd-geography-import-{suffix}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn geojson_preserves_mixed_geometry_z_and_nested_properties() {
        let root = workspace();
        fs::write(
            root.join("mixed.geojson"),
            r#"{"type":"FeatureCollection","features":[
                {"type":"Feature","geometry":{"type":"Point","coordinates":[1,2,3]},
                 "properties":{"count":7,"nested":{"enabled":true}}},
                {"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]},
                 "properties":null}] }"#,
        )
        .unwrap();

        let dataset = read_geojson(&root, Path::new("mixed.geojson")).unwrap();
        assert_eq!(dataset.features.len(), 2);
        assert!(matches!(
            dataset.features[0].geometry,
            Some(GeoGeometry::Point(Coordinate { z: Some(3.0), .. }))
        ));
        assert_eq!(dataset.features[0].properties["count"], FieldValue::I64(7));
        assert!(matches!(
            dataset.features[0].properties["nested"],
            FieldValue::Json(_)
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn workspace_resolution_rejects_parent_traversal() {
        let root = workspace();
        let result = read_geojson(&root, Path::new("../outside.geojson"));
        assert!(matches!(
            result,
            Err(ImportError::Missing | ImportError::OutsideWorkspace)
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shapefile_requires_index_and_attribute_sidecars() {
        let root = workspace();
        fs::write(root.join("roads.shp"), []).unwrap();
        let error = shapefile_sources(&root, Path::new("roads.shp")).unwrap_err();
        assert!(error.to_string().contains("sidecar is missing"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_geojson_is_reported_without_a_partial_dataset() {
        let root = workspace();
        fs::write(
            root.join("broken.geojson"),
            br#"{"type":"FeatureCollection","features":["#,
        )
        .unwrap();
        let error = read_geojson(&root, Path::new("broken.geojson")).unwrap_err();
        assert!(error.to_string().contains("malformed GeoJSON"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_geotiff_is_reported() {
        let root = workspace();
        fs::write(root.join("broken.tif"), b"not a tiff").unwrap();
        assert!(read_geotiff(&root, Path::new("broken.tif")).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn source_fingerprint_changes_with_consumed_content() {
        let root = workspace();
        let source = root.join("source.geojson");
        fs::write(&source, b"first").unwrap();
        let first = crate::fingerprint_files([source.clone()]).unwrap();
        fs::write(&source, b"second, with a different length").unwrap();
        let second = crate::fingerprint_files([source]).unwrap();
        assert_ne!(first, second);
        fs::remove_dir_all(root).unwrap();
    }
}
