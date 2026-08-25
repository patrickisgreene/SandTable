use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    elements::variables::VariableType,
    graph::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
};

/// Writes a value *from* the graph back into a file-level variable -- one `Input` port per
/// variable (a sink). Its `entries` field is regenerated entirely by
/// `widgets::variables::sync::sync_variable_node_ports` (reflect-path-set directly, then
/// re-serialized into this card's own [`NodeProperties`](crate::widgets::NodeProperties)) to keep
/// it in step with the `Variables` resource: `NodeSpec` methods only ever see `&self`, so this
/// node can't read that resource itself.
#[derive(Debug, Default, PartialEq, Eq, Hash, Clone)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct VariableOutput {
    entries: BTreeMap<SmolStr, VariableType>,
}

impl NodeSpec for VariableOutput {
    fn category(&self) -> Option<SmolStr> { Some("Control".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            renamable: false,
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        self.entries
            .iter()
            .map(|(name, ty)| {
                (
                    name.clone(),
                    PortDescriptor {
                        ty:        ty.as_type(),
                        direction: PortDirection::Input,
                    },
                )
            })
            .collect()
    }
}
