use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    node::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
    types::{PrimitiveType, Type},
};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct ReadTextFile;

impl NodeSpec for ReadTextFile {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

    fn style(&self) -> crate::node::NodeStyle {
        NodeStyle {
            push_targetable: true,
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut output = BTreeMap::default();
        output.insert(
            "path".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Path),
                direction: PortDirection::Input,
            },
        );
        output.insert(
            "content".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::String),
                direction: PortDirection::Output,
            },
        );
        output
    }
}
