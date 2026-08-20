use std::collections::BTreeMap;

use bevy::{feathers::display::label, prelude::*};
use derive_more::Display;
use strum::{EnumIter, EnumString};

use crate::{
    node::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, ReflectNodeSpec},
    types::{MathPrimitive, MathType, PrimitiveType, Type},
    widgets::{NodePropertyMarker, enum_select},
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
}

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct Constant {
    kind: ConstantKind,
}

impl NodeSpec for Constant {
    fn style(&self) -> NodeStyle {
        NodeStyle {
            header: Box::new(header(self.kind)),
            footer: Box::new(footer(self.kind)),
            ..Default::default()
        }
    }

    fn ports(&self) -> crate::node::Ports {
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

    fn apply_property(&mut self, name: &str, value: &sndfile::SndData) {
        if name == "kind"
            && let sndfile::SndData::String(kind) = value
            && let Ok(kind) = kind.parse::<ConstantKind>()
        {
            self.kind = kind;
        }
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
    match item {
        ConstantKind::Bool => crate::widgets::type_input(PrimitiveType::Bool),
        ConstantKind::I32 => {
            crate::widgets::type_input(PrimitiveType::Math(MathType::Primitive(MathPrimitive::I32)))
        },
        ConstantKind::U32 => {
            crate::widgets::type_input(PrimitiveType::Math(MathType::Primitive(MathPrimitive::U32)))
        },
        ConstantKind::F32 => {
            crate::widgets::type_input(PrimitiveType::Math(MathType::Primitive(MathPrimitive::F32)))
        },
        ConstantKind::F64 => {
            crate::widgets::type_input(PrimitiveType::Math(MathType::Primitive(MathPrimitive::F64)))
        },
        ConstantKind::String => crate::widgets::type_input(PrimitiveType::String),
        ConstantKind::Path => crate::widgets::type_input(PrimitiveType::Path),
        ConstantKind::Json => crate::widgets::type_input(PrimitiveType::Json),
        ConstantKind::Ron => crate::widgets::type_input(PrimitiveType::Ron),
    }
}
