use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    elements::variables::VariableType,
    graph::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
};

/// Reads file-level variables *into* the graph -- one `Output` port per variable (a source, same
/// convention as `Constant`'s single port). Its `entries` field is regenerated entirely by
/// `widgets::variables::sync::sync_variable_node_ports` (reflect-path-set directly, then
/// re-serialized into this card's own [`NodeProperties`](crate::widgets::NodeProperties)) to keep
/// it in step with the `Variables` resource: `NodeSpec` methods only ever see `&self`, so this
/// node can't read that resource itself.
#[derive(Debug, Default, PartialEq, Eq, Hash, Clone)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct VariableInput {
    entries: BTreeMap<SmolStr, VariableType>,
}

impl NodeSpec for VariableInput {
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
                        direction: PortDirection::Output,
                    },
                )
            })
            .collect()
    }
}
