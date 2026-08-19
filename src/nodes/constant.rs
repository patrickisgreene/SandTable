use std::collections::BTreeMap;

use bevy::prelude::*;
use strum::{EnumIter, EnumString};

use crate::{
    node::{NodeSpec, PortDescriptor, PortDirection},
    types::{MathPrimitive, MathType, PrimitiveType, Type},
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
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
pub struct Constant {
    kind: ConstantKind,
}

impl NodeSpec for Constant {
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
}
