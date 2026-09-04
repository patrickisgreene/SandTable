//! Raw-value envelope helpers shared by every Geography node file.
//!
//! `VectorDataset`/`RasterLayer`/`GeoDataset`-typed ports always carry the same `GeoDataset`
//! envelope (see [`crate::GeoDataset::to_raw_value`]) so `GraphTypeSystem::can_convert`'s
//! zero-cost `Cast` between those three exact types holds. Every other structured value
//! (`Feature`, bare `Geometry`, field arrays/scalars, `Bounds`, `Schema`, `Crs`) gets its own
//! small envelope through the same `PlainValue::Raw` escape hatch, mirroring
//! `crates/geometry/src/nodes/value.rs`.

use snd_exec::{ExecutionError, NodeDiagnostic, PlainValue, PortValues, RuntimeValue};

use crate::{
    Bounds, Crs, FieldColumn, FieldValue, GeoDataset, GeoFeature, GeoGeometry, RasterLayer, Schema,
    VectorDataset,
};

fn raw<'a>(inputs: &'a PortValues, name: &str) -> Result<&'a snd_file::RawValue, ExecutionError> {
    match inputs.get(name) {
        Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) => Ok(raw),
        Some(_) => Err(invalid_input(name, "expected a structured Geography value")),
        None => Err(ExecutionError::MissingInput { port: name.into() }),
    }
}

fn invalid_input(port: &str, message: impl Into<String>) -> ExecutionError {
    ExecutionError::Diagnostics {
        diagnostics: vec![NodeDiagnostic::new(message).at_port(port)],
    }
}

fn raw_output(name: &str, raw: snd_file::RawValue) -> PortValues {
    [(name.into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into()
}

fn decode_failed(message: String) -> ExecutionError { ExecutionError::NodeFailed { message } }

pub(crate) fn dataset_input(inputs: &PortValues, name: &str) -> Result<GeoDataset, ExecutionError> {
    GeoDataset::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}

pub(crate) fn dataset_output(name: &str, value: GeoDataset) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(
        name,
        value.to_raw_value().map_err(decode_failed)?,
    ))
}

pub(crate) fn vector_input(
    inputs: &PortValues,
    name: &str,
) -> Result<VectorDataset, ExecutionError> {
    match dataset_input(inputs, name)? {
        GeoDataset::Vector(dataset) => Ok(dataset),
        GeoDataset::Raster(_) => Err(invalid_input(
            name,
            "expected a vector dataset, found a raster layer",
        )),
    }
}

pub(crate) fn vector_output(
    name: &str,
    dataset: VectorDataset,
) -> Result<PortValues, ExecutionError> {
    dataset_output(name, GeoDataset::Vector(dataset))
}

pub(crate) fn raster_input(inputs: &PortValues, name: &str) -> Result<RasterLayer, ExecutionError> {
    match dataset_input(inputs, name)? {
        GeoDataset::Raster(layer) => Ok(layer),
        GeoDataset::Vector(_) => Err(invalid_input(
            name,
            "expected a raster layer, found a vector dataset",
        )),
    }
}

pub(crate) fn raster_output(name: &str, layer: RasterLayer) -> Result<PortValues, ExecutionError> {
    dataset_output(name, GeoDataset::Raster(layer))
}

pub(crate) fn feature_input(inputs: &PortValues, name: &str) -> Result<GeoFeature, ExecutionError> {
    GeoFeature::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}

pub(crate) fn feature_output(
    name: &str,
    feature: GeoFeature,
) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(
        name,
        feature.to_raw_value().map_err(decode_failed)?,
    ))
}

pub(crate) fn geometry_input(
    inputs: &PortValues,
    name: &str,
) -> Result<GeoGeometry, ExecutionError> {
    GeoGeometry::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}

pub(crate) fn geometry_output(
    name: &str,
    geometry: GeoGeometry,
) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(
        name,
        geometry.to_raw_value().map_err(decode_failed)?,
    ))
}

pub(crate) fn crs_input(inputs: &PortValues, name: &str) -> Result<Crs, ExecutionError> {
    Crs::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}

pub(crate) fn crs_output(name: &str, crs: Crs) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(name, crs.to_raw_value().map_err(decode_failed)?))
}

pub(crate) fn bounds_input(inputs: &PortValues, name: &str) -> Result<Bounds, ExecutionError> {
    Bounds::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}

pub(crate) fn bounds_output(name: &str, bounds: Bounds) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(
        name,
        bounds.to_raw_value().map_err(decode_failed)?,
    ))
}

pub(crate) fn schema_output(name: &str, schema: Schema) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(
        name,
        schema.to_raw_value().map_err(decode_failed)?,
    ))
}

pub(crate) fn field_array_input(
    inputs: &PortValues,
    name: &str,
) -> Result<FieldColumn, ExecutionError> {
    FieldColumn::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}

pub(crate) fn field_array_output(
    name: &str,
    column: FieldColumn,
) -> Result<PortValues, ExecutionError> {
    Ok(raw_output(
        name,
        column.to_raw_value().map_err(decode_failed)?,
    ))
}

pub(crate) fn field_scalar_input(
    inputs: &PortValues,
    name: &str,
) -> Result<FieldValue, ExecutionError> {
    FieldValue::from_raw_value(raw(inputs, name)?).map_err(decode_failed)
}
