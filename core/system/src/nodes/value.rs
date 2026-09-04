use std::path::Path;

use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue, input};

pub(crate) fn value<'a>(
    inputs: &'a PortValues,
    name: &str,
) -> Result<&'a PlainValue, ExecutionError> {
    input(inputs, name)
}

pub(crate) fn output(name: &str, value: PlainValue) -> PortValues {
    [(name.into(), RuntimeValue::Cpu(value))].into()
}

pub(crate) fn bool_value(inputs: &PortValues, name: &str) -> Result<bool, ExecutionError> {
    match value(inputs, name)? {
        PlainValue::Bool(value) => Ok(*value),
        _ => type_error(name, "Bool"),
    }
}

pub(crate) fn string_value<'a>(
    inputs: &'a PortValues,
    name: &str,
) -> Result<&'a str, ExecutionError> {
    match value(inputs, name)? {
        PlainValue::String(value) => Ok(value),
        _ => type_error(name, "String"),
    }
}

pub(crate) fn u64_value(inputs: &PortValues, name: &str) -> Result<u64, ExecutionError> {
    match value(inputs, name)? {
        PlainValue::Uint(value) => Ok((*value).into()),
        PlainValue::Uint64(value) => Ok(*value),
        _ => type_error(name, "U64"),
    }
}

pub(crate) fn array_value<'a>(
    inputs: &'a PortValues,
    name: &str,
) -> Result<&'a [PlainValue], ExecutionError> {
    match value(inputs, name)? {
        PlainValue::Array(values) => Ok(values),
        _ => type_error(name, "Array"),
    }
}

pub(crate) fn path_value<'a>(
    inputs: &'a PortValues,
    name: &str,
) -> Result<&'a Path, ExecutionError> {
    match value(inputs, name)? {
        PlainValue::Path(value) => Ok(value),
        _ => type_error(name, "Path"),
    }
}

pub(crate) fn type_error<T>(port: &str, expected: &str) -> Result<T, ExecutionError> {
    Err(ExecutionError::TypeMismatch {
        port:     port.into(),
        expected: expected.into(),
        actual:   "other".into(),
    })
}
