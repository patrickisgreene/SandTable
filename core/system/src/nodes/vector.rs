use bevy::{feathers::display::label, prelude::*};
use derive_more::Display;
use smol_str::SmolStr;
use snd_editor::{elements::NodePropertyMarker, widgets::enum_select};
use snd_exec::{ExecutionError, PlainValue, PortValues};
use snd_graph::{
    CpuExecute, NodeSpec, NodeStyle, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec,
};
use strum::EnumIter;

use super::value::{output, value};
use crate::{PortType, Type};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect, Display, EnumIter)]
pub enum VectorKind {
    #[display("Vec2")]
    Vec2,
    #[default]
    #[display("Vec3")]
    Vec3,
    #[display("Vec4")]
    Vec4,
}
impl VectorKind {
    fn ty(self) -> Type {
        match self {
            Self::Vec2 => Type::Vec2F32,
            Self::Vec3 => Type::Vec3F32,
            Self::Vec4 => Type::Vec4F32,
        }
    }

    fn dimensions(self) -> usize {
        match self {
            Self::Vec2 => 2,
            Self::Vec3 => 3,
            Self::Vec4 => 4,
        }
    }
}
fn components(v: &PlainValue) -> Result<Vec4, ExecutionError> {
    Ok(match v {
        PlainValue::Vec2(v) => v.extend(0.0).extend(0.0),
        PlainValue::Vec3(v) => v.extend(0.0),
        PlainValue::Vec4(v) => *v,
        _ => {
            return Err(ExecutionError::NodeFailed {
                message: "floating-point vector required".into(),
            });
        },
    })
}
fn vector(kind: VectorKind, v: Vec4) -> PlainValue {
    match kind {
        VectorKind::Vec2 => PlainValue::Vec2(v.xy()),
        VectorKind::Vec3 => PlainValue::Vec3(v.xyz()),
        VectorKind::Vec4 => PlainValue::Vec4(v),
    }
}
fn vector_ports(kind: VectorKind, names: &[&str]) -> Ports {
    names
        .iter()
        .map(|n| {
            (
                (*n).into(),
                PortDescriptor::input(PortType::exact(kind.ty())),
            )
        })
        .chain(std::iter::once((
            "value".into(),
            PortDescriptor::output(PortType::exact(kind.ty())),
        )))
        .collect()
}

/// One `label` + `enum_select` pair, tagged with [`NodePropertyMarker`] naming the reflected field
/// it edits -- the same pattern `SubgraphInput::header` uses for its single `ty` field.
fn enum_field<E: strum::IntoEnumIterator + std::fmt::Display + Copy + Send + Sync + 'static>(
    text: &'static str,
    marker: &'static str,
    initial: E,
) -> impl Scene {
    bsn! {
        (
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(4),
            }
            Children [
                label(text),
                (
                    enum_select(initial)
                    NodePropertyMarker({smol_str::SmolStr::new_static(marker)})
                )
            ]
        )
    }
}

/// Header for every plain `{ kind: VectorKind }` node (`ComposeVector`, `DecomposeVector`,
/// `VectorLength`, `Normalize`) -- lets Vec2/Vec3/Vec4 actually be picked instead of being stuck on
/// `VectorKind`'s `#[default]` `Vec3`.
fn kind_header(kind: VectorKind) -> impl SceneList { bsn_list![enum_field("kind", "kind", kind)] }

/// `VectorMath` has two reflected fields to expose: which vector width to operate on, and which
/// operation to apply.
fn vector_math_header(kind: VectorKind, operation: VectorMathKind) -> impl SceneList {
    bsn_list![(
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            enum_field("kind", "kind", kind),
            enum_field("op", "operation", operation),
        ]
    )]
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ComposeVector {
    pub kind: VectorKind,
}
impl NodeSpec for ComposeVector {
    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(kind_header(self.kind)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut p = Ports::new();
        for n in ["x", "y", "z", "w"]
            .into_iter()
            .take(self.kind.dimensions())
        {
            p.insert(n.into(), PortDescriptor::input(PortType::exact(Type::F32)));
        }
        p.insert(
            "value".into(),
            PortDescriptor::output(PortType::exact(self.kind.ty())),
        );
        p
    }
}
impl CpuExecute for ComposeVector {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let f = |n| match value(i, n)? {
            PlainValue::Float(v) => Ok(*v),
            _ => Err(ExecutionError::NodeFailed {
                message: format!("{n} must be F32"),
            }),
        };
        let v = Vec4::new(
            f("x")?,
            f("y")?,
            if self.kind.dimensions() > 2 {
                f("z")?
            } else {
                0.0
            },
            if self.kind.dimensions() > 3 {
                f("w")?
            } else {
                0.0
            },
        );
        Ok(output("value", vector(self.kind, v)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct DecomposeVector {
    pub kind: VectorKind,
}
impl NodeSpec for DecomposeVector {
    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(kind_header(self.kind)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut p = Ports::from([(
            "value".into(),
            PortDescriptor::input(PortType::exact(self.kind.ty())),
        )]);
        for n in ["x", "y", "z", "w"]
            .into_iter()
            .take(self.kind.dimensions())
        {
            p.insert(n.into(), PortDescriptor::output(PortType::exact(Type::F32)));
        }
        p
    }
}
impl CpuExecute for DecomposeVector {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let v = components(value(i, "value")?)?;
        Ok([
            ("x".into(), v.x),
            ("y".into(), v.y),
            ("z".into(), v.z),
            ("w".into(), v.w),
        ]
        .into_iter()
        .take(self.kind.dimensions())
        .map(|(n, v)| (n, snd_exec::RuntimeValue::Cpu(PlainValue::Float(v))))
        .collect())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect, Display, EnumIter)]
pub enum VectorMathKind {
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Min,
    Max,
    Reflect,
    Project,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VectorMath {
    pub kind:      VectorKind,
    pub operation: VectorMathKind,
}
impl NodeSpec for VectorMath {
    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(vector_math_header(self.kind, self.operation)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports { vector_ports(self.kind, &["a", "b"]) }
}
impl CpuExecute for VectorMath {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (a, b) = (components(value(i, "a")?)?, components(value(i, "b")?)?);
        let v = match self.operation {
            VectorMathKind::Add => a + b,
            VectorMathKind::Subtract => a - b,
            VectorMathKind::Multiply => a * b,
            VectorMathKind::Divide => a / b,
            VectorMathKind::Min => a.min(b),
            VectorMathKind::Max => a.max(b),
            VectorMathKind::Reflect => a - 2.0 * a.dot(b) * b,
            VectorMathKind::Project => {
                let d = b.length_squared();
                if d == 0.0 {
                    Vec4::ZERO
                } else {
                    b * (a.dot(b) / d)
                }
            },
        };
        Ok(output("value", vector(self.kind, v)))
    }
}

macro_rules! vector_scalar_node {
    ($name:ident,$expr:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name {
            pub kind: VectorKind,
        }
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

            fn style(&self) -> NodeStyle {
                NodeStyle {
                    header: Box::new(kind_header(self.kind)),
                    ..Default::default()
                }
            }

            fn ports(&self) -> Ports {
                [
                    (
                        "a".into(),
                        PortDescriptor::input(PortType::exact(self.kind.ty())),
                    ),
                    (
                        "b".into(),
                        PortDescriptor::input(PortType::exact(self.kind.ty())),
                    ),
                    (
                        "value".into(),
                        PortDescriptor::output(PortType::exact(Type::F32)),
                    ),
                ]
                .into()
            }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
                let (a, b) = (components(value(i, "a")?)?, components(value(i, "b")?)?);
                Ok(output("value", PlainValue::Float(($expr)(a, b))))
            }
        }
    };
}
vector_scalar_node!(DotProduct, |a: Vec4, b: Vec4| a.dot(b));
vector_scalar_node!(Distance, |a: Vec4, b: Vec4| a.distance(b));

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CrossProduct;
impl NodeSpec for CrossProduct {
    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports { vector_ports(VectorKind::Vec3, &["a", "b"]) }
}
impl CpuExecute for CrossProduct {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (a, b) = (
            components(value(i, "a")?)?.xyz(),
            components(value(i, "b")?)?.xyz(),
        );
        Ok(output("value", PlainValue::Vec3(a.cross(b))))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct VectorLength {
    pub kind: VectorKind,
}
impl NodeSpec for VectorLength {
    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(kind_header(self.kind)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        [
            (
                "input".into(),
                PortDescriptor::input(PortType::exact(self.kind.ty())),
            ),
            (
                "value".into(),
                PortDescriptor::output(PortType::exact(Type::F32)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for VectorLength {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        Ok(output(
            "value",
            PlainValue::Float(components(value(i, "input")?)?.length()),
        ))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Normalize {
    pub kind: VectorKind,
}
impl NodeSpec for Normalize {
    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(kind_header(self.kind)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports { vector_ports(self.kind, &["input"]) }
}
impl CpuExecute for Normalize {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let v = components(value(i, "input")?)?;
        Ok(output(
            "value",
            vector(self.kind, v.try_normalize().unwrap_or(Vec4::ZERO)),
        ))
    }
}

fn transform_ports(decompose: bool) -> Ports {
    let io = if decompose {
        snd_graph::PortDirection::Output
    } else {
        snd_graph::PortDirection::Input
    };
    let descriptor = |ty| {
        if io == snd_graph::PortDirection::Input {
            PortDescriptor::input(PortType::exact(ty))
        } else {
            PortDescriptor::output(PortType::exact(ty))
        }
    };
    [
        ("translation".into(), descriptor(Type::Vec3F32)),
        ("rotation".into(), descriptor(Type::Quat)),
        ("scale".into(), descriptor(Type::Vec3F32)),
        (
            "value".into(),
            if decompose {
                PortDescriptor::input(PortType::exact(Type::Transform))
            } else {
                PortDescriptor::output(PortType::exact(Type::Transform))
            },
        ),
    ]
    .into()
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ComposeTransform;
impl NodeSpec for ComposeTransform {
    fn category(&self) -> Option<SmolStr> { Some("Transform".into()) }

    fn ports(&self) -> Ports { transform_ports(false) }
}
impl CpuExecute for ComposeTransform {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let t = match value(i, "translation")? {
            PlainValue::Vec3(v) => *v,
            _ => Vec3::ZERO,
        };
        let r = match value(i, "rotation")? {
            PlainValue::Quat(v) => *v,
            _ => Quat::IDENTITY,
        };
        let s = match value(i, "scale")? {
            PlainValue::Vec3(v) => *v,
            _ => Vec3::ONE,
        };
        Ok(output(
            "value",
            PlainValue::Transform(Transform {
                translation: t,
                rotation:    r,
                scale:       s,
            }),
        ))
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct DecomposeTransform;
impl NodeSpec for DecomposeTransform {
    fn category(&self) -> Option<SmolStr> { Some("Transform".into()) }

    fn ports(&self) -> Ports { transform_ports(true) }
}
impl CpuExecute for DecomposeTransform {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let PlainValue::Transform(v) = value(i, "value")? else {
            return Err(ExecutionError::NodeFailed {
                message: "Transform required".into(),
            });
        };
        Ok([
            (
                "translation".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Vec3(v.translation)),
            ),
            (
                "rotation".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Quat(v.rotation)),
            ),
            (
                "scale".into(),
                snd_exec::RuntimeValue::Cpu(PlainValue::Vec3(v.scale)),
            ),
        ]
        .into())
    }
}

macro_rules! transform_node {
    ($name:ident,$point:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, CpuExecute)]
        pub struct $name;
        impl NodeSpec for $name {
            fn category(&self) -> Option<SmolStr> { Some("Transform".into()) }

            fn ports(&self) -> Ports {
                [
                    (
                        "transform".into(),
                        PortDescriptor::input(PortType::exact(Type::Transform)),
                    ),
                    (
                        "input".into(),
                        PortDescriptor::input(PortType::exact(Type::Vec3F32)),
                    ),
                    (
                        "value".into(),
                        PortDescriptor::output(PortType::exact(Type::Vec3F32)),
                    ),
                ]
                .into()
            }
        }
        impl CpuExecute for $name {
            fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
                let PlainValue::Transform(t) = value(i, "transform")? else {
                    return Err(ExecutionError::NodeFailed {
                        message: "Transform required".into(),
                    });
                };
                let PlainValue::Vec3(v) = value(i, "input")? else {
                    return Err(ExecutionError::NodeFailed {
                        message: "Vec3 required".into(),
                    });
                };
                Ok(output("value", PlainValue::Vec3(($point)(t, *v))))
            }
        }
    };
}
transform_node!(TransformPoint, |t: &Transform, v: Vec3| t
    .transform_point(v));
transform_node!(TransformDirection, |t: &Transform, v: Vec3| t.rotation
    * (t.scale * v));

pub struct VectorNodesPlugin;
impl Plugin for VectorNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<VectorKind>()
            .register_type::<ComposeVector>()
            .register_type::<DecomposeVector>()
            .register_type::<VectorMathKind>()
            .register_type::<VectorMath>()
            .register_type::<DotProduct>()
            .register_type::<CrossProduct>()
            .register_type::<VectorLength>()
            .register_type::<Distance>()
            .register_type::<Normalize>()
            .register_type::<ComposeTransform>()
            .register_type::<DecomposeTransform>()
            .register_type::<TransformPoint>()
            .register_type::<TransformDirection>();
    }
}
