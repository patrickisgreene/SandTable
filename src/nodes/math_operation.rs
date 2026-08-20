use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use strum::{EnumIter, EnumString};

use crate::{
    node::{NodeSpec, PortDescriptor, PortDirection, ReflectNodeSpec},
    types::{MathPrimitive, MathType, PrimitiveType, Type},
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum MathOperationKind {
    #[default]
    Addition,
    Subtraction,
    Division,
    Mulltiplication,
}

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct MathOperation {
    kind: MathOperationKind,
}

impl NodeSpec for MathOperation {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> crate::node::Ports {
        let mut ports = BTreeMap::new();

        ports.insert(
            "a".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::I32,
                ))),
                direction: PortDirection::Input,
            },
        );

        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::I32,
                ))),
                direction: PortDirection::Output,
            },
        );

        ports.insert(
            "b".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::I32,
                ))),
                direction: PortDirection::Input,
            },
        );

        ports
    }
}
