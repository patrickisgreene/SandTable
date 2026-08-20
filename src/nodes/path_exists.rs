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
pub struct PathExists;

impl NodeSpec for PathExists {
    fn category(&self) -> Option<SmolStr> { Some("FileSystem".into()) }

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
            "output".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Bool),
                direction: PortDirection::Output,
            },
        );
        output
    }
}
