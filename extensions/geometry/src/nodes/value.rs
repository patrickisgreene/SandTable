use bevy::prelude::Vec3;
use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue};

use crate::{GeometryCurve, GeometryMesh, GeometryPoints, GeometryValue, GeometryVolume};

pub(crate) fn output(name: &str, value: GeometryValue) -> Result<PortValues, ExecutionError> {
    let raw = value
        .to_raw_value()
        .map_err(|message| ExecutionError::NodeFailed { message })?;
    Ok([(name.into(), RuntimeValue::Cpu(PlainValue::Raw(raw)))].into())
}

/// Validates before wrapping, mirroring `primitives.rs`'s `generated()` helper but usable for any
/// of the four geometry primitives, not just `Mesh`.
pub(crate) fn validated_output(
    name: &str,
    value: GeometryValue,
) -> Result<PortValues, ExecutionError> {
    value
        .validate()
        .map_err(|errors| ExecutionError::NodeFailed {
            message: format!("produced an invalid geometry value: {errors:?}"),
        })?;
    output(name, value)
}

fn kind_name(value: &GeometryValue) -> &'static str {
    match value {
        GeometryValue::Points(_) => "Points",
        GeometryValue::Curve(_) => "Curve",
        GeometryValue::Volume(_) => "Volume",
        GeometryValue::Mesh(_) => "Mesh",
    }
}

pub(crate) fn expect_mesh(value: GeometryValue) -> Result<GeometryMesh, ExecutionError> {
    match value {
        GeometryValue::Mesh(mesh) => Ok(mesh),
        other => Err(ExecutionError::NodeFailed {
            message: format!("expected a Mesh, found {}", kind_name(&other)),
        }),
    }
}

pub(crate) fn expect_points(value: GeometryValue) -> Result<GeometryPoints, ExecutionError> {
    match value {
        GeometryValue::Points(points) => Ok(points),
        other => Err(ExecutionError::NodeFailed {
            message: format!("expected Points, found {}", kind_name(&other)),
        }),
    }
}

pub(crate) fn expect_curve(value: GeometryValue) -> Result<GeometryCurve, ExecutionError> {
    match value {
        GeometryValue::Curve(curve) => Ok(curve),
        other => Err(ExecutionError::NodeFailed {
            message: format!("expected a Curve, found {}", kind_name(&other)),
        }),
    }
}

pub(crate) fn expect_volume(value: GeometryValue) -> Result<GeometryVolume, ExecutionError> {
    match value {
        GeometryValue::Volume(volume) => Ok(volume),
        other => Err(ExecutionError::NodeFailed {
            message: format!("expected a Volume, found {}", kind_name(&other)),
        }),
    }
}

pub(crate) fn input(inputs: &PortValues, name: &str) -> Result<GeometryValue, ExecutionError> {
    let Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) = inputs.get(name) else {
        return match inputs.get(name) {
            Some(_) => Err(ExecutionError::NodeFailed {
                message: format!("'{name}' is not a geometry value"),
            }),
            None => Err(ExecutionError::MissingInput { port: name.into() }),
        };
    };
    GeometryValue::from_raw_value(raw).map_err(|message| ExecutionError::NodeFailed { message })
}

fn plain<'a>(inputs: &'a PortValues, name: &str) -> Result<&'a PlainValue, ExecutionError> {
    snd_exec::input(inputs, name)
}

pub(crate) fn vec3_value(inputs: &PortValues, name: &str) -> Result<Vec3, ExecutionError> {
    match plain(inputs, name)? {
        PlainValue::Vec3(value) => Ok(*value),
        _ => type_error(name, "Vec3F32"),
    }
}

pub(crate) fn plain_output(name: &str, value: PlainValue) -> PortValues {
    [(name.into(), RuntimeValue::Cpu(value))].into()
}

fn type_error<T>(port: &str, expected: &str) -> Result<T, ExecutionError> {
    Err(ExecutionError::TypeMismatch {
        port:     port.into(),
        expected: expected.into(),
        actual:   "other".into(),
    })
}
