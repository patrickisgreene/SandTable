use bevy::prelude::*;
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::value::{output, value};
use crate::{PortType, Type};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum ArithmeticKind {
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum MinMaxKind {
    #[default]
    Min,
    Max,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum RoundKind {
    #[default]
    Round,
    Floor,
    Ceil,
    Truncate,
}

fn numeric_ports(names: &[&str]) -> Ports {
    names
        .iter()
        .map(|name| {
            (
                (*name).into(),
                PortDescriptor::input(PortType::category("Math/Numeric")),
            )
        })
        .chain(std::iter::once((
            "value".into(),
            PortDescriptor::output(PortType::category("Math/Numeric")),
        )))
        .collect()
}
fn number(value: &PlainValue) -> Result<f64, ExecutionError> {
    Ok(match value {
        PlainValue::Uint(v) => (*v).into(),
        PlainValue::Int(v) => (*v).into(),
        PlainValue::Float(v) => (*v).into(),
        PlainValue::Double(v) => *v,
        PlainValue::Int64(v) => *v as f64,
        PlainValue::Uint64(v) => *v as f64,
        _ => {
            return Err(ExecutionError::NodeFailed {
                message: "numeric input required".into(),
            });
        },
    })
}
fn preserve(template: &PlainValue, value: f64) -> PlainValue {
    match template {
        PlainValue::Uint(_) => PlainValue::Uint(value as u32),
        PlainValue::Int(_) => PlainValue::Int(value as i32),
        PlainValue::Float(_) => PlainValue::Float(value as f32),
        PlainValue::Double(_) => PlainValue::Double(value),
        PlainValue::Int64(_) => PlainValue::Int64(value as i64),
        PlainValue::Uint64(_) => PlainValue::Uint64(value as u64),
        _ => PlainValue::Double(value),
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Arithmetic {
    pub operation: ArithmeticKind,
}
impl NodeSpec for Arithmetic {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports { numeric_ports(&["a", "b"]) }
}
impl CpuExecute for Arithmetic {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = value(inputs, "a")?;
        let (x, y) = (number(a)?, number(value(inputs, "b")?)?);
        let result = match self.operation {
            ArithmeticKind::Add => x + y,
            ArithmeticKind::Subtract => x - y,
            ArithmeticKind::Multiply => x * y,
            ArithmeticKind::Divide if y == 0.0 => {
                return Err(ExecutionError::NodeFailed {
                    message: "division by zero".into(),
                });
            },
            ArithmeticKind::Divide => x / y,
            ArithmeticKind::Remainder if y == 0.0 => {
                return Err(ExecutionError::NodeFailed {
                    message: "remainder by zero".into(),
                });
            },
            ArithmeticKind::Remainder => x % y,
        };
        Ok(output("value", preserve(a, result)))
    }
}

macro_rules! unary_numeric {
    ($name:ident, $body:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

            fn ports(&self) -> Ports { numeric_ports(&["input"]) }
        }
        impl CpuExecute for $name {
            fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
                let input = value(inputs, "input")?;
                Ok(output("value", preserve(input, ($body)(number(input)?))))
            }
        }
    };
}
unary_numeric!(Absolute, |v: f64| v.abs());

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Clamp;
impl NodeSpec for Clamp {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports { numeric_ports(&["input", "min", "max"]) }
}
impl CpuExecute for Clamp {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let t = value(i, "input")?;
        let min = number(value(i, "min")?)?;
        let max = number(value(i, "max")?)?;
        if min > max {
            return Err(ExecutionError::NodeFailed {
                message: "clamp minimum exceeds maximum".into(),
            });
        }
        Ok(output("value", preserve(t, number(t)?.clamp(min, max))))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MinMax {
    pub operation: MinMaxKind,
}
impl NodeSpec for MinMax {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports { numeric_ports(&["a", "b"]) }
}
impl CpuExecute for MinMax {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let a = value(i, "a")?;
        let (x, y) = (number(a)?, number(value(i, "b")?)?);
        Ok(output(
            "value",
            preserve(
                a,
                match self.operation {
                    MinMaxKind::Min => x.min(y),
                    MinMaxKind::Max => x.max(y),
                },
            ),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Power;
impl NodeSpec for Power {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports { numeric_ports(&["base", "exponent"]) }
}
impl CpuExecute for Power {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let b = value(i, "base")?;
        Ok(output(
            "value",
            preserve(b, number(b)?.powf(number(value(i, "exponent")?)?)),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Round {
    pub operation: RoundKind,
}
impl NodeSpec for Round {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::any_of(enumset::enum_set!(Type::F32 | Type::F64))),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::any_of(enumset::enum_set!(Type::F32 | Type::F64))),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Round {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let t = value(i, "input")?;
        let v = number(t)?;
        Ok(output(
            "value",
            preserve(
                t,
                match self.operation {
                    RoundKind::Round => v.round(),
                    RoundKind::Floor => v.floor(),
                    RoundKind::Ceil => v.ceil(),
                    RoundKind::Truncate => v.trunc(),
                },
            ),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Remap {
    pub clamp: bool,
}
impl NodeSpec for Remap {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports {
        [
            "input",
            "source_min",
            "source_max",
            "target_min",
            "target_max",
        ]
        .into_iter()
        .map(|n| (n.into(), PortDescriptor::input(PortType::exact(Type::F64))))
        .chain(std::iter::once((
            "value".into(),
            PortDescriptor::output(PortType::exact(Type::F64)),
        )))
        .collect()
    }
}
impl CpuExecute for Remap {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (v, a, b, c, d) = (
            number(value(i, "input")?)?,
            number(value(i, "source_min")?)?,
            number(value(i, "source_max")?)?,
            number(value(i, "target_min")?)?,
            number(value(i, "target_max")?)?,
        );
        if a == b {
            return Err(ExecutionError::NodeFailed {
                message: "source range has zero length".into(),
            });
        }
        let mut t = (v - a) / (b - a);
        if self.clamp {
            t = t.clamp(0.0, 1.0)
        }
        Ok(output("value", PlainValue::Double(c + t * (d - c))))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Random;
impl NodeSpec for Random {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "seed".into(),
                PortDescriptor::input(PortType::exact(Type::U64)),
            ),
            (
                "min".into(),
                PortDescriptor::input(PortType::exact(Type::F64)),
            ),
            (
                "max".into(),
                PortDescriptor::input(PortType::exact(Type::F64)),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::F64)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for Random {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut x = match value(i, "seed")? {
            PlainValue::Uint64(v) => *v,
            PlainValue::Uint(v) => (*v).into(),
            _ => 0,
        };
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let (min, max) = (number(value(i, "min")?)?, number(value(i, "max")?)?);
        let t = x as f64 / u64::MAX as f64;
        Ok(output("value", PlainValue::Double(min + (max - min) * t)))
    }
}

pub struct MathNodesPlugin;
impl Plugin for MathNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ArithmeticKind>()
            .register_type::<Arithmetic>()
            .register_type::<Absolute>()
            .register_type::<Clamp>()
            .register_type::<MinMaxKind>()
            .register_type::<MinMax>()
            .register_type::<Power>()
            .register_type::<RoundKind>()
            .register_type::<Round>()
            .register_type::<Remap>()
            .register_type::<Random>();
    }
}
