use bevy::{feathers::display::label, prelude::*};
use smol_str::SmolStr;
use sndfile::SndData;

use crate::{
    node::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
    widgets::{NodePropertyMarker, enum_select, variables::VariableType},
};

/// Declares one parameter a parent [`super::Subgraph`] node passes into its nested graph -- one
/// node instance per parameter (not a `BTreeMap` of many like `VariableInput`), exposing a single
/// `Output`-direction port named `name`: the value flows from the subgraph's boundary into the
/// nested graph through this node. `name` is set via the card's own standard title-bar rename
/// (`NodeStyle::renamable`, persisted by `widgets::node::title_sync::sync_node_title`), not a
/// bespoke field on this node's own body.
#[derive(Debug, Default, PartialEq, Clone, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct SubgraphInput {
    name: SmolStr,
    ty:   VariableType,
}

impl NodeSpec for SubgraphInput {
    fn category(&self) -> Option<SmolStr> { Some("Control".into()) }

    // Falls back to the type-derived default (matching `NodeSpec::label`'s own default) until
    // renamed -- overridden so a reload doesn't forget a rename made via the title bar.
    fn label(&self) -> SmolStr {
        if self.name.is_empty() {
            crate::node::node_label::<Self>().into()
        } else {
            self.name.clone()
        }
    }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            renamable: false,
            header: Box::new(header(self.ty)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = Ports::default();
        if !self.name.is_empty() {
            ports.insert(
                self.name.clone(),
                PortDescriptor {
                    ty:        self.ty.as_type(),
                    direction: PortDirection::Output,
                },
            );
        }
        ports
    }

    fn apply_property(&mut self, name: &str, value: &SndData) {
        match (name, value) {
            ("name", SndData::String(v)) => self.name = SmolStr::new(v),
            ("type", SndData::String(v)) => {
                if let Ok(ty) = v.parse::<VariableType>() {
                    self.ty = ty;
                }
            },
            _ => {},
        }
    }
}

fn header(ty: VariableType) -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
            }
            Children [
                label("type"),
                (
                    enum_select(ty)
                    NodePropertyMarker({smol_str::SmolStr::new_static("type")})
                )
            ]
        )
    ]
}
