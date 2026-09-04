//! Typed field-expression nodes: `Property`, `GeometryType`, `SelectProperties`,
//! `RenameProperty`, `RemoveProperty`, `CastProperty`, `SetProperty`, `FilterFeatures`, and the
//! comparison/boolean/conditional/numeric/string family. Array ports carry a whole-dataset
//! [`FieldColumn`] (one [`FieldValue`] per feature), mirroring Geometry's `SampleAttribute`/
//! `SetAttribute` vectorized-array model rather than a per-feature compiler loop.

use std::collections::BTreeSet;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, NodeDiagnostic, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeSpec, NodeVerify, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec, ReflectNodeVerify,
};

use super::{
    geometry_util::geometry_family_name,
    value::{field_array_input, field_array_output, vector_input, vector_output},
};
use crate::{FieldColumn, FieldKind, FieldValue, GeographyTypeSystem, PortType, Type};

fn failed(message: impl Into<String>) -> ExecutionError {
    ExecutionError::NodeFailed {
        message: message.into(),
    }
}

fn verify_names(names: &[SmolStr]) -> Vec<NodeDiagnostic> {
    let mut seen = BTreeSet::new();
    let mut diagnostics = Vec::new();
    for name in names {
        if name.is_empty() {
            diagnostics.push(NodeDiagnostic::new("property names cannot be empty"));
        } else if !seen.insert(name) {
            diagnostics.push(NodeDiagnostic::new(format!(
                "property '{name}' is selected more than once"
            )));
        }
    }
    diagnostics
}

fn require_same_length(a: &FieldColumn, b: &FieldColumn) -> Result<(), ExecutionError> {
    if a.0.len() != b.0.len() {
        return Err(failed("field arrays must have the same length"));
    }
    Ok(())
}

fn column_kind(column: &FieldColumn, name: &str) -> Result<Option<FieldKind>, ExecutionError> {
    let mut actual = None;
    for value in &column.0 {
        let Some(kind) = FieldKind::of(value) else {
            continue;
        };
        if let Some(existing) = actual
            && existing != kind
        {
            return Err(failed(format!(
                "field array '{name}' mixes {existing:?} and {kind:?} values"
            )));
        }
        actual = Some(kind);
    }
    Ok(actual)
}

#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct Property {
    pub name: SmolStr,
    pub kind: FieldKind,
}
impl NodeVerify for Property {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        self.name
            .is_empty()
            .then(|| NodeDiagnostic::new("property name cannot be empty"))
            .into_iter()
            .collect()
    }
}
impl Default for Property {
    fn default() -> Self {
        Self {
            name: "value".into(),
            kind: FieldKind::default(),
        }
    }
}
impl NodeSpec for Property {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact_array(self.kind.ty())),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Property {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let dataset = vector_input(inputs, "dataset")?;
        let mut bad_ids = Vec::new();
        let values = dataset
            .features
            .iter()
            .map(|feature| match feature.properties.get(&self.name) {
                None => FieldValue::Null,
                Some(FieldValue::Null) => FieldValue::Null,
                Some(value) if FieldKind::of(value) == Some(self.kind) => value.clone(),
                Some(_) => {
                    bad_ids.push(feature.id);
                    FieldValue::Null
                },
            })
            .collect();
        if !bad_ids.is_empty() {
            return Err(failed(format!(
                "property '{}' does not have kind {:?} on features {bad_ids:?}",
                self.name, self.kind
            )));
        }
        field_array_output("value", FieldColumn(values))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GeometryType;
impl NodeSpec for GeometryType {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact_array(Type::FieldString)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for GeometryType {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let dataset = vector_input(inputs, "dataset")?;
        let values = dataset
            .features
            .iter()
            .map(|feature| match &feature.geometry {
                None => FieldValue::Null,
                Some(geometry) => FieldValue::Text(geometry_family_name(geometry).into()),
            })
            .collect();
        field_array_output("value", FieldColumn(values))
    }
}

fn dataset_transform_ports() -> Ports {
    [
        (
            "dataset".into(),
            PortDescriptor::input(PortType::exact(Type::VectorDataset)),
        ),
        (
            "result".into(),
            PortDescriptor::output(PortType::exact(Type::VectorDataset)),
        ),
    ]
    .into()
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct SelectProperties {
    pub names: Vec<SmolStr>,
}
impl NodeVerify for SelectProperties {
    fn verify(&self) -> Vec<NodeDiagnostic> { verify_names(&self.names) }
}
impl NodeSpec for SelectProperties {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports { dataset_transform_ports() }
}
impl CpuExecute for SelectProperties {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let keep: BTreeSet<&SmolStr> = self.names.iter().collect();
        for feature in &mut dataset.features {
            feature.properties.retain(|name, _| keep.contains(name));
        }
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct RenameProperty {
    pub from: SmolStr,
    pub to:   SmolStr,
}
impl NodeVerify for RenameProperty {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        [(&self.from, "source"), (&self.to, "destination")]
            .into_iter()
            .filter(|(name, _)| name.is_empty())
            .map(|(_, role)| NodeDiagnostic::new(format!("{role} property name cannot be empty")))
            .collect()
    }
}
impl NodeSpec for RenameProperty {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports { dataset_transform_ports() }
}
impl CpuExecute for RenameProperty {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        if self.from != self.to
            && dataset
                .features
                .iter()
                .any(|feature| feature.properties.contains_key(&self.to))
        {
            return Err(failed(format!(
                "column '{}' already exists; remove or rename it first",
                self.to
            )));
        }
        crate::rename_property(&mut dataset, &self.from, self.to.clone());
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct RemoveProperty {
    pub name: SmolStr,
}
impl NodeVerify for RemoveProperty {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        self.name
            .is_empty()
            .then(|| NodeDiagnostic::new("property name cannot be empty"))
            .into_iter()
            .collect()
    }
}
impl NodeSpec for RemoveProperty {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports { dataset_transform_ports() }
}
impl CpuExecute for RemoveProperty {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        for feature in &mut dataset.features {
            feature.properties.remove(&self.name);
        }
        vector_output("result", dataset)
    }
}

fn cast_value(value: &FieldValue, target: FieldKind) -> Result<FieldValue, String> {
    use FieldValue::*;
    Ok(match (value, target) {
        (Null, _) => Null,
        (Bool(v), FieldKind::Bool) => Bool(*v),
        (Bool(v), FieldKind::Text) => Text(v.to_string().into()),
        (Text(v), FieldKind::Bool) => match v.as_str() {
            "true" => Bool(true),
            "false" => Bool(false),
            _ => return Err(format!("'{v}' is not a valid bool")),
        },
        (I64(v), FieldKind::I64) => I64(*v),
        (I64(v), FieldKind::F64) => F64(*v as f64),
        (I64(v), FieldKind::Text) => Text(v.to_string().into()),
        (F64(v), FieldKind::F64) => F64(*v),
        (F64(v), FieldKind::I64) => {
            if !v.is_finite() || v.fract() != 0.0 {
                return Err(format!("{v} is not an exact integer"));
            }
            I64(*v as i64)
        },
        (F64(v), FieldKind::Text) => Text(v.to_string().into()),
        (Text(v), FieldKind::I64) => v
            .parse::<i64>()
            .map(I64)
            .map_err(|_| format!("'{v}' is not a valid integer"))?,
        (Text(v), FieldKind::F64) => v
            .parse::<f64>()
            .map(F64)
            .map_err(|_| format!("'{v}' is not a valid float"))?,
        (Date(v), FieldKind::Date) => Date(v.clone()),
        (Date(v), FieldKind::Text) => Text(v.clone()),
        (Text(v), FieldKind::Date) => Date(v.clone()),
        (Json(v), FieldKind::Json) => Json(v.clone()),
        (Json(v), FieldKind::Text) => Text(v.clone().into()),
        (Text(v), FieldKind::Json) => {
            serde_json::from_str::<serde_json::Value>(v)
                .map_err(|error| format!("'{v}' is not valid JSON: {error}"))?;
            Json(v.to_string())
        },
        (Text(v), FieldKind::Text) => Text(v.clone()),
        (value, target) => return Err(format!("cannot cast {value:?} to {target:?}")),
    })
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct CastProperty {
    pub name:   SmolStr,
    pub target: FieldKind,
}
impl NodeVerify for CastProperty {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        self.name
            .is_empty()
            .then(|| NodeDiagnostic::new("property name cannot be empty"))
            .into_iter()
            .collect()
    }
}
impl NodeSpec for CastProperty {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports { dataset_transform_ports() }
}
impl CpuExecute for CastProperty {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let mut diagnostics = Vec::new();
        for feature in &mut dataset.features {
            if let Some(value) = feature.properties.get(&self.name) {
                match cast_value(value, self.target) {
                    Ok(converted) => {
                        feature.properties.insert(self.name.clone(), converted);
                    },
                    Err(message) => diagnostics.push(
                        NodeDiagnostic::new(message).for_subject("feature", feature.id.to_string()),
                    ),
                }
            }
        }
        if !diagnostics.is_empty() {
            return Err(ExecutionError::Diagnostics { diagnostics });
        }
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct SetProperty {
    pub name: SmolStr,
    pub kind: FieldKind,
}
impl NodeVerify for SetProperty {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        self.name
            .is_empty()
            .then(|| NodeDiagnostic::new("property name cannot be empty"))
            .into_iter()
            .collect()
    }
}
impl NodeSpec for SetProperty {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "value".into(),
                PortDescriptor::input(PortType::exact_array(self.kind.ty())),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::VectorDataset)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for SetProperty {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let value = field_array_input(inputs, "value")?;
        if value.0.len() != dataset.features.len() {
            return Err(failed(
                "the value array must have one entry per feature in the dataset",
            ));
        }
        let invalid = value
            .0
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                FieldKind::of(value)
                    .filter(|kind| *kind != self.kind)
                    .map(|kind| {
                        format!(
                            "feature {}: expected {:?}, found {kind:?}",
                            dataset.features[index].id, self.kind
                        )
                    })
            })
            .collect::<Vec<_>>();
        if !invalid.is_empty() {
            return Err(failed(invalid.join("; ")));
        }
        for (feature, value) in dataset.features.iter_mut().zip(value.0) {
            feature.properties.insert(self.name.clone(), value);
        }
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FilterFeatures;
impl NodeSpec for FilterFeatures {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "dataset".into(),
                PortDescriptor::input(PortType::exact(Type::VectorDataset)),
            ),
            (
                "predicate".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldBool)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::VectorDataset)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FilterFeatures {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut dataset = vector_input(inputs, "dataset")?;
        let predicate = field_array_input(inputs, "predicate")?;
        if predicate.0.len() != dataset.features.len() {
            return Err(failed(
                "the predicate array must have one entry per feature in the dataset",
            ));
        }
        if predicate
            .0
            .iter()
            .any(|value| !matches!(value, FieldValue::Bool(_) | FieldValue::Null))
        {
            return Err(failed(
                "the predicate array must contain only boolean or null values",
            ));
        }
        // A null predicate value excludes the feature -- unlike `DeleteFeatures`'s selection mask,
        // which is a kill-list where null/absent means "keep" instead.
        let mut index = 0;
        dataset.features.retain(|_| {
            let keep = matches!(predicate.0.get(index), Some(FieldValue::Bool(true)));
            index += 1;
            keep
        });
        vector_output("result", dataset)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum FieldCompareKind {
    #[default]
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

fn field_ordering(a: &FieldValue, b: &FieldValue) -> Option<std::cmp::Ordering> {
    use FieldValue::*;
    match (a, b) {
        (I64(a), I64(b)) => a.partial_cmp(b),
        (F64(a), F64(b)) => a.partial_cmp(b),
        (Text(a), Text(b)) => a.partial_cmp(b),
        (Date(a), Date(b)) => a.partial_cmp(b),
        _ => None,
    }
}

fn field_ports(names: &[&str], output: &str, ty: PortType) -> Ports {
    names
        .iter()
        .map(|name| ((*name).into(), PortDescriptor::input(ty.clone())))
        .chain(std::iter::once((
            output.into(),
            PortDescriptor::output(ty.clone()),
        )))
        .collect()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldCompare {
    pub operation: FieldCompareKind,
}
impl NodeSpec for FieldCompare {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "a".into(),
                PortDescriptor::input(PortType::category("Geography/Field")),
            ),
            (
                "b".into(),
                PortDescriptor::input(PortType::category("Geography/Field")),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact_array(Type::FieldBool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FieldCompare {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = field_array_input(inputs, "a")?;
        let b = field_array_input(inputs, "b")?;
        require_same_length(&a, &b)?;
        let mut result = Vec::with_capacity(a.0.len());
        for (x, y) in a.0.iter().zip(b.0.iter()) {
            let value = if matches!(x, FieldValue::Null) || matches!(y, FieldValue::Null) {
                FieldValue::Null
            } else {
                let (kind_x, kind_y) = (FieldKind::of(x), FieldKind::of(y));
                if kind_x != kind_y {
                    return Err(failed(format!(
                        "FieldCompare requires matching kinds, found {kind_x:?} and {kind_y:?}"
                    )));
                }
                match self.operation {
                    FieldCompareKind::Equal => FieldValue::Bool(x == y),
                    FieldCompareKind::NotEqual => FieldValue::Bool(x != y),
                    _ => {
                        let Some(ordering) = field_ordering(x, y) else {
                            return Err(failed(format!(
                                "{kind_x:?} does not support ordering comparisons"
                            )));
                        };
                        FieldValue::Bool(match self.operation {
                            FieldCompareKind::Less => ordering.is_lt(),
                            FieldCompareKind::LessEqual => ordering.is_le(),
                            FieldCompareKind::Greater => ordering.is_gt(),
                            FieldCompareKind::GreaterEqual => ordering.is_ge(),
                            FieldCompareKind::Equal | FieldCompareKind::NotEqual => unreachable!(),
                        })
                    },
                }
            };
            result.push(value);
        }
        field_array_output("value", FieldColumn(result))
    }
}

fn as_bool(value: &FieldValue) -> Result<Option<bool>, ExecutionError> {
    match value {
        FieldValue::Null => Ok(None),
        FieldValue::Bool(value) => Ok(Some(*value)),
        other => Err(failed(format!(
            "expected a boolean field value, found {other:?}"
        ))),
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum FieldBooleanKind {
    #[default]
    And,
    Or,
    Xor,
    Nand,
    Nor,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldBoolean {
    pub operation: FieldBooleanKind,
}
impl NodeSpec for FieldBoolean {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        field_ports(&["a", "b"], "value", PortType::exact_array(Type::FieldBool))
    }
}
impl CpuExecute for FieldBoolean {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = field_array_input(inputs, "a")?;
        let b = field_array_input(inputs, "b")?;
        require_same_length(&a, &b)?;
        let mut result = Vec::with_capacity(a.0.len());
        for (x, y) in a.0.iter().zip(b.0.iter()) {
            let (x, y) = (as_bool(x)?, as_bool(y)?);
            let value = match self.operation {
                FieldBooleanKind::And => match (x, y) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                },
                FieldBooleanKind::Or => match (x, y) {
                    (Some(true), _) | (_, Some(true)) => Some(true),
                    (Some(false), Some(false)) => Some(false),
                    _ => None,
                },
                FieldBooleanKind::Xor => match (x, y) {
                    (Some(x), Some(y)) => Some(x ^ y),
                    _ => None,
                },
                FieldBooleanKind::Nand => match (x, y) {
                    (Some(false), _) | (_, Some(false)) => Some(true),
                    (Some(true), Some(true)) => Some(false),
                    _ => None,
                },
                FieldBooleanKind::Nor => match (x, y) {
                    (Some(true), _) | (_, Some(true)) => Some(false),
                    (Some(false), Some(false)) => Some(true),
                    _ => None,
                },
            };
            result.push(value.map_or(FieldValue::Null, FieldValue::Bool));
        }
        field_array_output("value", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldNot;
impl NodeSpec for FieldNot {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "value".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldBool)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact_array(Type::FieldBool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FieldNot {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let value = field_array_input(inputs, "value")?;
        let result = value
            .0
            .iter()
            .map(|value| match value {
                FieldValue::Null => Ok(FieldValue::Null),
                FieldValue::Bool(value) => Ok(FieldValue::Bool(!value)),
                other => Err(failed(format!(
                    "FieldNot expected boolean or null values, found {other:?}"
                ))),
            })
            .collect::<Result<Vec<_>, _>>()?;
        field_array_output("result", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldConditional;
impl NodeSpec for FieldConditional {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "condition".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldBool)),
            ),
            (
                "if_true".into(),
                PortDescriptor::input(PortType::category("Geography/Field")),
            ),
            (
                "if_false".into(),
                PortDescriptor::input(PortType::category("Geography/Field")),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::category("Geography/Field")),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FieldConditional {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let condition = field_array_input(inputs, "condition")?;
        let if_true = field_array_input(inputs, "if_true")?;
        let if_false = field_array_input(inputs, "if_false")?;
        require_same_length(&condition, &if_true)?;
        require_same_length(&condition, &if_false)?;
        let true_kind = column_kind(&if_true, "if_true")?;
        let false_kind = column_kind(&if_false, "if_false")?;
        if let (Some(a), Some(b)) = (true_kind, false_kind)
            && a != b
        {
            return Err(failed(format!(
                "if_true and if_false must share a kind, found {a:?} and {b:?}"
            )));
        }
        let mut result = Vec::with_capacity(condition.0.len());
        for ((condition, if_true), if_false) in condition
            .0
            .iter()
            .zip(if_true.0.iter())
            .zip(if_false.0.iter())
        {
            let value = match condition {
                FieldValue::Null => FieldValue::Null,
                FieldValue::Bool(true) => if_true.clone(),
                FieldValue::Bool(false) => if_false.clone(),
                other => {
                    return Err(failed(format!(
                        "condition must be a boolean field value, found {other:?}"
                    )));
                },
            };
            result.push(value);
        }
        field_array_output("value", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum FieldNumericKind {
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

fn numeric_i64(op: FieldNumericKind, x: i64, y: i64) -> FieldValue {
    use FieldNumericKind::*;
    match op {
        Add => x
            .checked_add(y)
            .map(FieldValue::I64)
            .unwrap_or(FieldValue::Null),
        Subtract => x
            .checked_sub(y)
            .map(FieldValue::I64)
            .unwrap_or(FieldValue::Null),
        Multiply => x
            .checked_mul(y)
            .map(FieldValue::I64)
            .unwrap_or(FieldValue::Null),
        Divide => (y != 0)
            .then(|| FieldValue::I64(x / y))
            .unwrap_or(FieldValue::Null),
        Remainder => (y != 0)
            .then(|| FieldValue::I64(x % y))
            .unwrap_or(FieldValue::Null),
    }
}

fn numeric_f64(op: FieldNumericKind, x: f64, y: f64) -> FieldValue {
    use FieldNumericKind::*;
    let result = match op {
        Add => x + y,
        Subtract => x - y,
        Multiply => x * y,
        Divide => x / y,
        Remainder => x % y,
    };
    if result.is_finite() {
        FieldValue::F64(result)
    } else {
        FieldValue::Null
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldNumeric {
    pub operation: FieldNumericKind,
}
impl NodeSpec for FieldNumeric {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        field_ports(
            &["a", "b"],
            "value",
            PortType::category("Geography/Field/Numeric"),
        )
    }
}
impl CpuExecute for FieldNumeric {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = field_array_input(inputs, "a")?;
        let b = field_array_input(inputs, "b")?;
        require_same_length(&a, &b)?;
        let mut result = Vec::with_capacity(a.0.len());
        for (x, y) in a.0.iter().zip(b.0.iter()) {
            let value = match (x, y) {
                (FieldValue::Null, _) | (_, FieldValue::Null) => FieldValue::Null,
                (FieldValue::I64(x), FieldValue::I64(y)) => numeric_i64(self.operation, *x, *y),
                (FieldValue::F64(x), FieldValue::F64(y)) => numeric_f64(self.operation, *x, *y),
                _ => {
                    return Err(failed(
                        "FieldNumeric operands must share the same concrete I64 or F64 kind",
                    ));
                },
            };
            result.push(value);
        }
        field_array_output("value", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldStringConcat;
impl NodeSpec for FieldStringConcat {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        field_ports(
            &["a", "b"],
            "value",
            PortType::exact_array(Type::FieldString),
        )
    }
}
impl CpuExecute for FieldStringConcat {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = field_array_input(inputs, "a")?;
        let b = field_array_input(inputs, "b")?;
        require_same_length(&a, &b)?;
        let result =
            a.0.iter()
                .zip(b.0.iter())
                .map(|(x, y)| match (x, y) {
                    (FieldValue::Text(x), FieldValue::Text(y)) => {
                        Ok(FieldValue::Text(format!("{x}{y}").into()))
                    },
                    (FieldValue::Null, _) | (_, FieldValue::Null) => Ok(FieldValue::Null),
                    _ => Err(failed("FieldStringConcat expected string or null values")),
                })
                .collect::<Result<Vec<_>, _>>()?;
        field_array_output("value", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum FieldStringPredicateKind {
    #[default]
    Contains,
    StartsWith,
    EndsWith,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldStringPredicate {
    pub operation: FieldStringPredicateKind,
}
impl NodeSpec for FieldStringPredicate {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "a".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldString)),
            ),
            (
                "b".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldString)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact_array(Type::FieldBool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FieldStringPredicate {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = field_array_input(inputs, "a")?;
        let b = field_array_input(inputs, "b")?;
        require_same_length(&a, &b)?;
        let result =
            a.0.iter()
                .zip(b.0.iter())
                .map(|(x, y)| match (x, y) {
                    (FieldValue::Text(x), FieldValue::Text(y)) => {
                        Ok(FieldValue::Bool(match self.operation {
                            FieldStringPredicateKind::Contains => x.contains(y.as_str()),
                            FieldStringPredicateKind::StartsWith => x.starts_with(y.as_str()),
                            FieldStringPredicateKind::EndsWith => x.ends_with(y.as_str()),
                        }))
                    },
                    (FieldValue::Null, _) | (_, FieldValue::Null) => Ok(FieldValue::Null),
                    _ => Err(failed(
                        "FieldStringPredicate expected string or null values",
                    )),
                })
                .collect::<Result<Vec<_>, _>>()?;
        field_array_output("value", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum FieldStringCaseKind {
    #[default]
    Upper,
    Lower,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldStringCase {
    pub operation: FieldStringCaseKind,
}
impl NodeSpec for FieldStringCase {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "value".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldString)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact_array(Type::FieldString)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FieldStringCase {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let value = field_array_input(inputs, "value")?;
        let result = value
            .0
            .iter()
            .map(|value| match value {
                FieldValue::Text(value) => Ok(FieldValue::Text(match self.operation {
                    FieldStringCaseKind::Upper => value.to_uppercase().into(),
                    FieldStringCaseKind::Lower => value.to_lowercase().into(),
                })),
                FieldValue::Null => Ok(FieldValue::Null),
                other => Err(failed(format!(
                    "FieldStringCase expected string or null values, found {other:?}"
                ))),
            })
            .collect::<Result<Vec<_>, _>>()?;
        field_array_output("result", FieldColumn(result))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct FieldStringLength;
impl NodeSpec for FieldStringLength {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Fields".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "value".into(),
                PortDescriptor::input(PortType::exact_array(Type::FieldString)),
            ),
            (
                "length".into(),
                PortDescriptor::output(PortType::exact_array(Type::FieldI64)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for FieldStringLength {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let value = field_array_input(inputs, "value")?;
        let result = value
            .0
            .iter()
            .map(|value| match value {
                FieldValue::Text(value) => Ok(FieldValue::I64(value.chars().count() as i64)),
                FieldValue::Null => Ok(FieldValue::Null),
                other => Err(failed(format!(
                    "FieldStringLength expected string or null values, found {other:?}"
                ))),
            })
            .collect::<Result<Vec<_>, _>>()?;
        field_array_output("length", FieldColumn(result))
    }
}

pub struct FieldsNodesPlugin;
impl Plugin for FieldsNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Property>()
            .register_type::<GeometryType>()
            .register_type::<SelectProperties>()
            .register_type::<RenameProperty>()
            .register_type::<RemoveProperty>()
            .register_type::<CastProperty>()
            .register_type::<SetProperty>()
            .register_type::<FilterFeatures>()
            .register_type::<FieldCompareKind>()
            .register_type::<FieldCompare>()
            .register_type::<FieldBooleanKind>()
            .register_type::<FieldBoolean>()
            .register_type::<FieldNot>()
            .register_type::<FieldConditional>()
            .register_type::<FieldNumericKind>()
            .register_type::<FieldNumeric>()
            .register_type::<FieldStringConcat>()
            .register_type::<FieldStringPredicateKind>()
            .register_type::<FieldStringPredicate>()
            .register_type::<FieldStringCaseKind>()
            .register_type::<FieldStringCase>()
            .register_type::<FieldStringLength>();
    }
}
