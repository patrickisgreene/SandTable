use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::value::{array_value, output, u64_value, value};
use crate::{PortType, Type};
fn arrays(names: &[&str]) -> Ports {
    names
        .iter()
        .map(|n| ((*n).into(), PortDescriptor::input(PortType::any_array())))
        .chain(std::iter::once((
            "values".into(),
            PortDescriptor::output(PortType::any_array()),
        )))
        .collect()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MakeArray {
    pub item_count: u8,
}
impl Default for MakeArray {
    fn default() -> Self { Self { item_count: 2 } }
}
impl NodeSpec for MakeArray {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports {
        (0..self.item_count.max(1))
            .map(|n| {
                (
                    format!("item_{n}").into(),
                    PortDescriptor::input(PortType::any()),
                )
            })
            .chain(std::iter::once((
                "values".into(),
                PortDescriptor::output(PortType::any_array()),
            )))
            .collect()
    }
}
impl CpuExecute for MakeArray {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "values",
            PlainValue::Array(
                (0..self.item_count.max(1))
                    .map(|n| value(i, &format!("item_{n}")).cloned())
                    .collect::<Result<_, _>>()?,
            ),
        ))
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ArrayLength;
impl NodeSpec for ArrayLength {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "values".into(),
                PortDescriptor::input(PortType::any_array()),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::U64)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ArrayLength {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "value",
            PlainValue::Uint64(array_value(i, "values")?.len() as u64),
        ))
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ArrayGet;
impl NodeSpec for ArrayGet {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "values".into(),
                PortDescriptor::input(PortType::any_array()),
            ),
            (
                "index".into(),
                PortDescriptor::input(PortType::exact(Type::U64)),
            ),
            ("value".into(), PortDescriptor::output(PortType::any())),
            (
                "valid".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ArrayGet {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let v = array_value(i, "values")?
            .get(u64_value(i, "index")? as usize)
            .cloned();
        Ok([
            (
                "value".into(),
                snd_exec::RuntimeValue::Cpu(v.clone().unwrap_or(PlainValue::Bool(false))),
            ),
            (
                "valid".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Bool(v.is_some())),
            ),
        ]
        .into())
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ArraySlice;
impl NodeSpec for ArraySlice {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "values".into(),
                PortDescriptor::input(PortType::any_array()),
            ),
            (
                "start".into(),
                PortDescriptor::input(PortType::exact(Type::U64)),
            ),
            (
                "length".into(),
                PortDescriptor::input(PortType::exact(Type::U64)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::any_array()),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ArraySlice {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = array_value(i, "values")?;
        let s = (u64_value(i, "start")? as usize).min(a.len());
        let e = s
            .saturating_add(u64_value(i, "length")? as usize)
            .min(a.len());
        Ok(output("result", PlainValue::Array(a[s..e].to_vec())))
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ArrayAppend;
impl NodeSpec for ArrayAppend {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "values".into(),
                PortDescriptor::input(PortType::any_array()),
            ),
            ("value".into(), PortDescriptor::input(PortType::any())),
            (
                "result".into(),
                PortDescriptor::output(PortType::any_array()),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ArrayAppend {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut a = array_value(i, "values")?.to_vec();
        a.push(value(i, "value")?.clone());
        Ok(output("result", PlainValue::Array(a)))
    }
}
macro_rules! binary_array {
    ($name:ident,$body:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

            fn ports(&self) -> Ports { arrays(&["a", "b"]) }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
                Ok(output(
                    "values",
                    PlainValue::Array(($body)(array_value(i, "a")?, array_value(i, "b")?)),
                ))
            }
        }
    };
}
binary_array!(ArrayConcat, |a: &[PlainValue], b: &[PlainValue]| a
    .iter()
    .chain(b)
    .cloned()
    .collect());
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ArrayContains;
impl NodeSpec for ArrayContains {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "values".into(),
                PortDescriptor::input(PortType::any_array()),
            ),
            ("value".into(), PortDescriptor::input(PortType::any())),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::Bool)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for ArrayContains {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "result",
            PlainValue::Bool(array_value(i, "values")?.contains(value(i, "value")?)),
        ))
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Reverse;
impl NodeSpec for Reverse {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports { arrays(&["input"]) }
}
impl CpuExecute for Reverse {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "values",
            PlainValue::Array(array_value(i, "input")?.iter().rev().cloned().collect()),
        ))
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Sort {
    pub descending: bool,
}
impl NodeSpec for Sort {
    fn category(&self) -> Option<SmolStr> { Some("Collection".into()) }

    fn ports(&self) -> Ports { arrays(&["input"]) }
}
impl CpuExecute for Sort {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut v = array_value(i, "input")?.to_vec();
        v.sort_by_key(|v| format!("{v:?}"));
        if self.descending {
            v.reverse()
        }
        Ok(output("values", PlainValue::Array(v)))
    }
}
pub struct CollectionNodesPlugin;
impl Plugin for CollectionNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<MakeArray>()
            .register_type::<ArrayLength>()
            .register_type::<ArrayGet>()
            .register_type::<ArraySlice>()
            .register_type::<ArrayAppend>()
            .register_type::<ArrayConcat>()
            .register_type::<ArrayContains>()
            .register_type::<Sort>()
            .register_type::<Reverse>();
    }
}
