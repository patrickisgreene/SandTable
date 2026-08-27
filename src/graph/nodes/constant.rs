use std::collections::BTreeMap;

use bevy::{feathers::display::label, prelude::*};
use derive_more::Display;
use snd_file::SndData;
use strum::{EnumIter, EnumString};

use crate::{
    elements::NodePropertyMarker,
    exec::{ExecutionError, PortValues, RuntimeValue},
    graph::{
        node::{
            CpuExecute, NodeSpec, NodeStyle, PortDescriptor, PortDirection, ReflectCpuExecute,
            ReflectNodeSpec,
        },
        types::{MathPrimitive, MathType, PrimitiveType, Type},
    },
    widgets::{enum_select, type_input_marked},
};

#[derive(Debug, Display, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum ConstantKind {
    #[default]
    I32,
    U32,
    F32,
    F64,
    Bool,
    String,
    Path,
    Json,
    Ron,
}

impl ConstantKind {
    fn as_type(&self) -> Type {
        match self {
            ConstantKind::I32 => {
                Type::Primitive(PrimitiveType::Math(MathType::Primitive(MathPrimitive::I32)))
            },
            ConstantKind::U32 => {
                Type::Primitive(PrimitiveType::Math(MathType::Primitive(MathPrimitive::U32)))
            },
            ConstantKind::F32 => {
                Type::Primitive(PrimitiveType::Math(MathType::Primitive(MathPrimitive::F32)))
            },
            ConstantKind::F64 => {
                Type::Primitive(PrimitiveType::Math(MathType::Primitive(MathPrimitive::F64)))
            },
            ConstantKind::Bool => Type::Primitive(PrimitiveType::Bool),
            ConstantKind::String => Type::Primitive(PrimitiveType::String),
            ConstantKind::Path => Type::Primitive(PrimitiveType::Path),
            ConstantKind::Json => Type::Primitive(PrimitiveType::Json),
            ConstantKind::Ron => Type::Primitive(PrimitiveType::Ron),
        }
    }

    /// Which of [`Constant`]'s value fields `footer()`'s widget for this kind edits -- see the
    /// per-field doc comments on `Constant` for why `U32` shares `I32`'s field, and
    /// `String`/`Path`/`Json`/`Ron` all share `text_value`.
    fn value_field(&self) -> smol_str::SmolStr {
        match self {
            ConstantKind::I32 | ConstantKind::U32 => smol_str::SmolStr::new_static("int_value"),
            ConstantKind::F32 => smol_str::SmolStr::new_static("float_value"),
            ConstantKind::F64 => smol_str::SmolStr::new_static("double_value"),
            ConstantKind::Bool => smol_str::SmolStr::new_static("bool_value"),
            ConstantKind::String | ConstantKind::Path | ConstantKind::Json | ConstantKind::Ron => {
                smol_str::SmolStr::new_static("text_value")
            },
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct Constant {
    kind:         ConstantKind,
    /// Backs `I32`/`U32` -- the numeric widget has no unsigned format (see `number_format_for`),
    /// so `U32` reuses this field too.
    int_value:    i32,
    float_value:  f32,
    double_value: f64,
    bool_value:   bool,
    /// Backs `String`/`Path`/`Json`/`Ron` -- all four render as the same plain text box.
    text_value:   String,
}

impl NodeSpec for Constant {
    fn style(&self) -> NodeStyle {
        NodeStyle {
            push_targetable: true,
            header: Box::new(header(self.kind)),
            footer: Box::new(footer(self.kind)),
            ..Default::default()
        }
    }

    fn ports(&self) -> crate::graph::node::Ports {
        let mut ports = BTreeMap::new();

        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        self.kind.as_type(),
                direction: PortDirection::Output,
            },
        );

        ports
    }
}

fn header(item: ConstantKind) -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_content: AlignContent::SpaceBetween
            }
            Children [
                label("type"),
                (
                    enum_select(item)
                    NodePropertyMarker({smol_str::SmolStr::new_static("kind")})
                )
            ]
        )
    ]
}

fn footer(item: ConstantKind) -> impl SceneList {
    let marker = item.value_field();
    match item {
        ConstantKind::Bool => type_input_marked(PrimitiveType::Bool, marker),
        ConstantKind::I32 => type_input_marked(
            PrimitiveType::Math(MathType::Primitive(MathPrimitive::I32)),
            marker,
        ),
        ConstantKind::U32 => type_input_marked(
            PrimitiveType::Math(MathType::Primitive(MathPrimitive::U32)),
            marker,
        ),
        ConstantKind::F32 => type_input_marked(
            PrimitiveType::Math(MathType::Primitive(MathPrimitive::F32)),
            marker,
        ),
        ConstantKind::F64 => type_input_marked(
            PrimitiveType::Math(MathType::Primitive(MathPrimitive::F64)),
            marker,
        ),
        ConstantKind::String => type_input_marked(PrimitiveType::String, marker),
        ConstantKind::Path => type_input_marked(PrimitiveType::Path, marker),
        ConstantKind::Json => type_input_marked(PrimitiveType::Json, marker),
        ConstantKind::Ron => type_input_marked(PrimitiveType::Ron, marker),
    }
}

impl CpuExecute for Constant {
    fn execute(&self, _inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let value = match self.kind {
            ConstantKind::I32 => SndData::Int(self.int_value),
            ConstantKind::U32 => SndData::Uint(self.int_value as u32),
            ConstantKind::F32 => SndData::Float(self.float_value),
            ConstantKind::F64 => SndData::Double(self.double_value),
            ConstantKind::Bool => SndData::Bool(self.bool_value),
            // `SndData` has no dedicated `Json`/`Ron` variant -- both are stored as their raw
            // source text, same as `String`.
            ConstantKind::String | ConstantKind::Json | ConstantKind::Ron => {
                SndData::String(self.text_value.clone())
            },
            ConstantKind::Path => SndData::Path(self.text_value.clone().into()),
        };

        let mut outputs = PortValues::new();
        outputs.insert("output".into(), RuntimeValue::Cpu(value));
        Ok(outputs)
    }
}
