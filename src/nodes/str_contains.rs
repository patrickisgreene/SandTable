use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    node::{NodeSpec, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
    types::{PrimitiveType, Type},
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct StrContains;

impl NodeSpec for StrContains {
    fn category(&self) -> Option<SmolStr> { Some("String".into()) }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "haystack".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "needle".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Bool),
                direction: PortDirection::Output,
            },
        );
        output
    }
}
