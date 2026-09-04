//! Geography graph data model and deterministic, headless operations.
//!
//! Importers must resolve paths through [`resolve_workspace_path`]. Dataset
//! dependencies can be folded into the execution cache with [`fingerprint_files`].

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

mod compiler;
mod import;
mod nodes;

use bevy::{math::DVec2, prelude::*};
pub use compiler::*;
use derive_more::Display;
pub use import::*;
pub use nodes::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_exec::{GraphExecutionKind, RegisterGraphExecutionExt};
use snd_graph::{Category, ConversionResult, GraphType, GraphTypeSystem, RegisterGraphTypeExt};
use strum::EnumIter;
use xxhash_rust::xxh3::Xxh3;

pub type FeatureId = u64;
pub type PortType = snd_graph::PortType<Type>;

#[derive(
    enumset::EnumSetType,
    Debug,
    Default,
    Reflect,
    Hash,
    Display,
    EnumIter,
    Serialize,
    Deserialize
)]
pub enum Type {
    #[default]
    VectorDataset,
    RasterLayer,
    GeoDataset,
    Crs,
    Feature,
    Geometry,
    Bounds,
    Schema,
    FieldBool,
    FieldI64,
    FieldF64,
    FieldString,
    FieldDate,
    FieldJson,
    Path,
}

pub struct GeographyTypeSystem;

impl GraphType for Type {
    type System = GeographyTypeSystem;

    fn category(self) -> Category {
        Category::new(match self {
            Self::VectorDataset | Self::RasterLayer | Self::GeoDataset => "Geography/Dataset",
            Self::Crs | Self::Bounds | Self::Schema => "Geography/Metadata",
            Self::Feature | Self::Geometry => "Geography/Vector",
            Self::FieldBool => "Geography/Field/Boolean",
            Self::FieldI64 | Self::FieldF64 => "Geography/Field/Numeric",
            Self::FieldString => "Geography/Field/String",
            Self::FieldDate => "Geography/Field/Date",
            Self::FieldJson => "Geography/Field/Json",
            Self::Path => "Geography/Basic",
        })
    }

    fn color(self) -> Color {
        match self {
            Self::VectorDataset => Color::srgb_u8(0x16, 0xa3, 0x4a),
            Self::RasterLayer => Color::srgb_u8(0x65, 0xa3, 0x0d),
            Self::GeoDataset => Color::srgb_u8(0x0d, 0x94, 0x88),
            Self::Crs => Color::srgb_u8(0x02, 0x89, 0xb8),
            Self::Bounds => Color::srgb_u8(0x0e, 0x7a, 0x9e),
            Self::Schema => Color::srgb_u8(0x0a, 0x66, 0x85),
            Self::Feature => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            Self::Geometry => Color::srgb_u8(0xea, 0x58, 0x0c),
            Self::FieldBool => Color::srgb_u8(0xef, 0x44, 0x44),
            Self::FieldI64 | Self::FieldF64 => Color::srgb_u8(0x22, 0xc5, 0x5e),
            Self::FieldString => Color::srgb_u8(0xec, 0x48, 0x99),
            Self::FieldDate => Color::srgb_u8(0xa8, 0x55, 0xf7),
            Self::FieldJson => Color::srgb_u8(0x8b, 0x5c, 0xf6),
            Self::Path => Color::srgb_u8(0x94, 0xa3, 0xb8),
        }
    }

    /// CRS metadata is the only Geography value authored directly on an unlinked input port.
    /// Dataset, feature, geometry, and field values are produced by nodes and are too structured
    /// for inline literal controls.
    fn is_literal(self) -> bool { matches!(self, Self::Crs | Self::Path) }
}

impl GraphTypeSystem for GeographyTypeSystem {
    type Type = Type;

    const ID: &'static str = "geography";

    fn can_convert(from: Type, to: Type) -> Option<ConversionResult> {
        matches!(
            (from, to),
            (Type::VectorDataset | Type::RasterLayer, Type::GeoDataset)
        )
        .then_some(ConversionResult::Cast)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum Crs {
    #[default]
    Unknown,
    Epsg(u32),
    Wkt(String),
}

impl Crs {
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode Crs: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes).map_err(|error| format!("could not decode Crs: {error}"))
    }
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct Coordinate {
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum GeoGeometry {
    Point(Coordinate),
    MultiPoint(Vec<Coordinate>),
    LineString(Vec<Coordinate>),
    MultiLineString(Vec<Vec<Coordinate>>),
    Polygon(Vec<Vec<Coordinate>>),
    MultiPolygon(Vec<Vec<Vec<Coordinate>>>),
    GeometryCollection(Vec<GeoGeometry>),
}

impl GeoGeometry {
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode GeoGeometry: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode GeoGeometry: {error}"))
    }
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum FieldValue {
    Null,
    Bool(bool),
    I64(i64),
    F64(f64),
    Text(SmolStr),
    Date(SmolStr),
    /// Canonical JSON text for nested GeoJSON arrays/objects.
    Json(String),
}

impl FieldValue {
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode FieldValue: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode FieldValue: {error}"))
    }
}

/// One `FieldValue` per feature, in feature order -- the wire payload for every array-typed
/// `FieldBool`/`FieldI64`/`FieldF64`/`FieldString`/`FieldDate`/`FieldJson` port.
#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct FieldColumn(pub Vec<FieldValue>);

impl FieldColumn {
    /// The concrete kind carried by the first non-`Null` element, or `None` if every element is
    /// `Null` (kind-agnostic, and accepted by any declared `FieldX` port).
    pub fn kind(&self) -> Option<FieldKind> { self.0.iter().find_map(FieldKind::of) }

    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode FieldColumn: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode FieldColumn: {error}"))
    }
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct GeoFeature {
    pub id:         FeatureId,
    pub geometry:   Option<GeoGeometry>,
    pub properties: BTreeMap<SmolStr, FieldValue>,
}

impl GeoFeature {
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode GeoFeature: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode GeoFeature: {error}"))
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct VectorDataset {
    pub crs:      Crs,
    pub features: Vec<GeoFeature>,
}

#[derive(Debug, Clone, Copy, PartialEq, Reflect, Serialize, Deserialize)]
pub struct GridTransform {
    pub origin:     DVec2,
    pub pixel_size: DVec2,
    pub rotation:   DVec2,
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum RasterSamples {
    U8(Vec<u8>),
    I16(Vec<i16>),
    U16(Vec<u16>),
    F32(Vec<f32>),
    F64(Vec<f64>),
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct RasterBand {
    pub name:    SmolStr,
    pub no_data: Option<f64>,
    pub samples: RasterSamples,
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct RasterLayer {
    pub crs:       Crs,
    pub width:     u32,
    pub height:    u32,
    pub transform: GridTransform,
    pub bands:     Vec<RasterBand>,
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum GeoDataset {
    Vector(VectorDataset),
    Raster(RasterLayer),
}

impl GeoDataset {
    pub fn crs(&self) -> &Crs {
        match self {
            Self::Vector(dataset) => &dataset.crs,
            Self::Raster(layer) => &layer.crs,
        }
    }

    /// Encodes the shared wire representation for every `VectorDataset`/`RasterLayer`/`GeoDataset`
    /// port: `GraphTypeSystem::can_convert` declares those three exact types as a zero-cost `Cast`
    /// (no conversion node inserted), which only holds if the bytes flowing through any of those
    /// ports are always this one envelope.
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode GeoDataset: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode GeoDataset: {error}"))
    }
}

/// A dataset's extent in its own CRS.
#[derive(Debug, Clone, Copy, PartialEq, Reflect, Serialize, Deserialize)]
pub struct Bounds {
    pub min: Coordinate,
    pub max: Coordinate,
}

impl Bounds {
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode Bounds: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode Bounds: {error}"))
    }
}

/// The concrete nullable scalar kind a feature property or field expression carries.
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
pub enum FieldKind {
    #[default]
    Bool,
    I64,
    F64,
    Text,
    Date,
    Json,
}

impl FieldKind {
    pub fn ty(self) -> Type {
        match self {
            Self::Bool => Type::FieldBool,
            Self::I64 => Type::FieldI64,
            Self::F64 => Type::FieldF64,
            Self::Text => Type::FieldString,
            Self::Date => Type::FieldDate,
            Self::Json => Type::FieldJson,
        }
    }

    /// The `FieldKind` a runtime [`FieldValue`] carries, or `None` for `FieldValue::Null` (which
    /// is compatible with a column/port of any kind).
    pub fn of(value: &FieldValue) -> Option<Self> {
        match value {
            FieldValue::Null => None,
            FieldValue::Bool(_) => Some(Self::Bool),
            FieldValue::I64(_) => Some(Self::I64),
            FieldValue::F64(_) => Some(Self::F64),
            FieldValue::Text(_) => Some(Self::Text),
            FieldValue::Date(_) => Some(Self::Date),
            FieldValue::Json(_) => Some(Self::Json),
        }
    }
}

/// A raster band's numeric sample type, independent of the concrete `Vec` a [`RasterSamples`]
/// variant carries.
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
pub enum RasterSampleType {
    #[default]
    U8,
    I16,
    U16,
    F32,
    F64,
}

impl RasterSamples {
    pub fn sample_type(&self) -> RasterSampleType {
        match self {
            Self::U8(_) => RasterSampleType::U8,
            Self::I16(_) => RasterSampleType::I16,
            Self::U16(_) => RasterSampleType::U16,
            Self::F32(_) => RasterSampleType::F32,
            Self::F64(_) => RasterSampleType::F64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct ColumnSchema {
    pub name:     SmolStr,
    /// `None` when every observed value for this column is `Null` (no concrete kind observed).
    pub kind:     Option<FieldKind>,
    pub nullable: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct VectorSchema {
    pub columns: Vec<ColumnSchema>,
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct BandSchema {
    pub name:        SmolStr,
    pub sample_type: RasterSampleType,
    pub has_no_data: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub struct RasterSchema {
    pub width:  u32,
    pub height: u32,
    pub bands:  Vec<BandSchema>,
}

#[derive(Debug, Clone, PartialEq, Reflect, Serialize, Deserialize)]
pub enum Schema {
    Vector(VectorSchema),
    Raster(RasterSchema),
}

impl Schema {
    pub fn to_raw_value(&self) -> Result<snd_file::RawValue, String> {
        Ok(snd_file::RawValue {
            type_path: <Self as bevy::reflect::TypePath>::type_path().into(),
            bytes:     ron::ser::to_string(self)
                .map_err(|error| format!("could not encode Schema: {error}"))?
                .into_bytes(),
        })
    }

    pub fn from_raw_value(value: &snd_file::RawValue) -> Result<Self, String> {
        if value.type_path != <Self as bevy::reflect::TypePath>::type_path() {
            return Err(format!(
                "expected {}, found {}",
                <Self as bevy::reflect::TypePath>::type_path(),
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode Schema: {error}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspacePathError {
    OutsideWorkspace,
    Missing,
    Io(String),
}

/// Resolves an existing input while preventing absolute paths and `..` escapes.
pub fn resolve_workspace_path(root: &Path, relative: &Path) -> Result<PathBuf, WorkspacePathError> {
    if relative.is_absolute() {
        return Err(WorkspacePathError::OutsideWorkspace);
    }
    let root = root
        .canonicalize()
        .map_err(|error| WorkspacePathError::Io(error.to_string()))?;
    let path = root.join(relative).canonicalize().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            WorkspacePathError::Missing
        } else {
            WorkspacePathError::Io(error.to_string())
        }
    })?;
    path.starts_with(&root)
        .then_some(path)
        .ok_or(WorkspacePathError::OutsideWorkspace)
}

/// Hashes canonical path, size, modification time and contents for compile-cache invalidation.
pub fn fingerprint_files(paths: impl IntoIterator<Item = PathBuf>) -> Result<u64, std::io::Error> {
    use std::{hash::Hasher, time::UNIX_EPOCH};
    let mut paths = paths.into_iter().collect::<Vec<_>>();
    paths.sort();
    let mut hash = Xxh3::new();
    for path in paths {
        let path = path.canonicalize()?;
        let metadata = path.metadata()?;
        hash.update(path.to_string_lossy().as_bytes());
        hash.update(&metadata.len().to_le_bytes());
        let modified = metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        hash.update(&modified.to_le_bytes());
        hash.update(&fs::read(path)?);
    }
    Ok(hash.finish())
}

pub fn assign_crs(dataset: &mut VectorDataset, crs: Crs) { dataset.crs = crs; }

pub fn assign_raster_crs(layer: &mut RasterLayer, crs: Crs) { layer.crs = crs; }

pub fn retain_features(
    dataset: &mut VectorDataset,
    mut predicate: impl FnMut(&GeoFeature) -> bool,
) {
    dataset.features.retain(|feature| predicate(feature));
}

pub fn rename_property(dataset: &mut VectorDataset, from: &str, to: SmolStr) {
    for feature in &mut dataset.features {
        if let Some(value) = feature.properties.remove(from) {
            feature.properties.insert(to.clone(), value);
        }
    }
}

pub struct GeographyPlugin;
impl Plugin for GeographyPlugin {
    fn build(&self, app: &mut App) {
        app.register_graph_type::<GeographyTypeSystem>()
            .register_graph_execution(GeographyTypeSystem::ID, GraphExecutionKind::Compile)
            .register_type::<Crs>()
            .register_type::<Coordinate>()
            .register_type::<GeoGeometry>()
            .register_type::<FieldValue>()
            .register_type::<FieldColumn>()
            .register_type::<FieldKind>()
            .register_type::<GeoFeature>()
            .register_type::<VectorDataset>()
            .register_type::<GridTransform>()
            .register_type::<RasterSampleType>()
            .register_type::<RasterSamples>()
            .register_type::<RasterBand>()
            .register_type::<RasterLayer>()
            .register_type::<GeoDataset>()
            .register_type::<Bounds>()
            .register_type::<ColumnSchema>()
            .register_type::<VectorSchema>()
            .register_type::<BandSchema>()
            .register_type::<RasterSchema>()
            .register_type::<Schema>();
        app.add_plugins(nodes::GeographyNodesPlugin);
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        app.register_graph_compiler(GeographyTypeSystem::ID, GeographyCompiler::new(registry));
    }
}
