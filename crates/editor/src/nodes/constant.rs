use std::collections::BTreeMap;

use bevy::{feathers::display::label_small, prelude::*};
use derive_more::Display;
use snd_file::SndData;
use snd_graph::{
    CpuExecute, NodeSpec, NodeStyle, PortDescriptor, ReflectCpuExecute, ReflectNodeSpec,
    exec::{ExecutionError, PortValues, RuntimeValue},
    types::{PortType, Type},
};
use strum::{EnumIter, EnumString};

use crate::{
    elements::NodePropertyMarker,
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
            ConstantKind::I32 => Type::I32,
            ConstantKind::U32 => Type::U32,
            ConstantKind::F32 => Type::F32,
            ConstantKind::F64 => Type::F64,
            ConstantKind::Bool => Type::Bool,
            ConstantKind::String => Type::String,
            ConstantKind::Path => Type::Path,
            ConstantKind::Json => Type::Json,
            ConstantKind::Ron => Type::Ron,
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
            footer: footer(self.kind),
            ..Default::default()
        }
    }

    fn ports(&self) -> snd_graph::Ports {
        let mut ports = BTreeMap::new();

        ports.insert(
            "output".into(),
            PortDescriptor::output(PortType::exact(self.kind.as_type())),
        );

        ports
    }
}

fn header(item: ConstantKind) -> impl SceneList {
    // No explicit `width` -- this card has no sized ECS ancestor to bound a `Val::Percent`
    // against, so one here would resolve against the full window/canvas size instead of this
    // row's own content (see `nodes::shape_constant::shape_row`'s own doc comment for the full
    // mechanism). `justify_content`/`align_content: SpaceBetween` went with it -- both were only
    // ever pushing content to the two ends of that now-gone full-width row.
    bsn_list![
        (
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(8),
                align_items: AlignItems::Center,
            }
            Children [
                label_small("type"),
                (
                    enum_select(item)
                    NodePropertyMarker({smol_str::SmolStr::new_static("kind")})
                )
            ]
        )
    ]
}

fn footer(item: ConstantKind) -> Box<dyn SceneList> {
    type_input_marked(item.as_type(), item.value_field())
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
