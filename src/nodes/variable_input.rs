use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    node::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
    widgets::variables::{VARIABLE_PORT_PREFIX, VariableType},
};

/// Reads file-level variables *into* the graph -- one `Output` port per variable (a source, same
/// convention as `Constant`'s single port). Ports are regenerated entirely from `NodeProperties`
/// (see `widgets::variables::sync::sync_variable_node_ports`, which keeps them in step with the
/// `Variables` resource): `NodeSpec` methods only ever see `&self`, so this node can't read that
/// resource itself -- the property map is the only channel in.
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

    fn apply_property(&mut self, name: &str, value: &sndfile::SndData) {
        let Some(var_name) = name.strip_prefix(VARIABLE_PORT_PREFIX) else {
            return;
        };
        let sndfile::SndData::String(ty) = value else {
            return;
        };
        if let Ok(ty) = ty.parse::<VariableType>() {
            self.entries.insert(SmolStr::new(var_name), ty);
        }
    }
}
