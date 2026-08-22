mod input;
mod output;

use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::ThemedText,
    },
    prelude::*,
    ui_widgets::Activate,
};
pub use input::*;
pub use output::*;
use smol_str::SmolStr;
use sndfile::{GraphNodeId, SndData};

use crate::{
    editor::commands::EditorCommandsExt,
    node::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
    widgets::{NodeGraphId, variables::VariableType},
};

/// Property-key prefixes for a [`Subgraph`] node's cached port list -- one entry per
/// `SubgraphInput`/`SubgraphOutput` node declared inside its nested graph, kept in step by
/// `editor::commands::subgraph_support::resync_subgraph_ports` (run once, when exiting the
/// subgraph -- see that function's docs for why not continuously). Mirrors the
/// `VARIABLE_PORT_PREFIX` scheme `VariableInput`/`VariableOutput` use, split by direction since
/// both live on this one node.
pub const SUBGRAPH_INPUT_PORT_PREFIX: &str = "input.";
pub const SUBGRAPH_OUTPUT_PORT_PREFIX: &str = "output.";

/// A node containing another graph stored in the same file. `subgraph_id` is `None` only for the
/// brief instant between `NodeRegistry::get_descriptor`'s initial default-construction and
/// `AddNode` minting the real id a few lines later -- never otherwise observable. `inputs`/
/// `outputs` are this card's own cached view of its nested graph's `SubgraphInput`/
/// `SubgraphOutput` declarations, re-synced on exiting the subgraph (see `SUBGRAPH_INPUT_PORT_PREFIX`
/// docs above). `name` is set by the card's own standard title-bar rename (`NodeStyle::renamable`,
/// persisted by `widgets::node::title_sync::sync_node_title`) -- there's no bespoke name field
/// here, unlike `VariableInput`/`VariableOutput`.
#[derive(Debug, Default, PartialEq, Clone, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct Subgraph {
    subgraph_id: Option<GraphNodeId>,
    name:        SmolStr,
    inputs:      BTreeMap<SmolStr, VariableType>,
    outputs:     BTreeMap<SmolStr, VariableType>,
}

impl NodeSpec for Subgraph {
    fn category(&self) -> Option<SmolStr> { Some("Control".into()) }

    // Overridden so distinct `Subgraph` instances get distinct labels -- otherwise every one of
    // them would show up in the breadcrumb as the same generic "Subgraph", and a reload would
    // forget a rename made via the title bar (see `title_sync::sync_node_title`'s docs).
    fn label(&self) -> SmolStr {
        if self.name.is_empty() {
            "Subgraph".into()
        } else {
            self.name.clone()
        }
    }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            footer: Box::new(footer()),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::new();
        for (name, ty) in &self.inputs {
            ports.insert(
                name.clone(),
                PortDescriptor {
                    ty:        ty.as_type(),
                    direction: PortDirection::Input,
                },
            );
        }
        for (name, ty) in &self.outputs {
            ports.insert(
                name.clone(),
                PortDescriptor {
                    ty:        ty.as_type(),
                    direction: PortDirection::Output,
                },
            );
        }
        ports
    }

    fn apply_property(&mut self, name: &str, value: &SndData) {
        if name == "subgraph_id" {
            if let SndData::Uuid(id) = value {
                self.subgraph_id = Some(*id);
            }
            return;
        }
        if name == "name" {
            if let SndData::String(name) = value {
                self.name = SmolStr::new(name);
            }
            return;
        }
        let SndData::String(ty) = value else { return };
        let Ok(ty) = ty.parse::<VariableType>() else {
            return;
        };
        if let Some(port_name) = name.strip_prefix(SUBGRAPH_INPUT_PORT_PREFIX) {
            self.inputs.insert(SmolStr::new(port_name), ty);
        } else if let Some(port_name) = name.strip_prefix(SUBGRAPH_OUTPUT_PORT_PREFIX) {
            self.outputs.insert(SmolStr::new(port_name), ty);
        }
    }
}

fn footer() -> impl SceneList {
    bsn_list![
        (
            @FeathersButton {
                @caption: bsn! { Text("Open \u{2197}") ThemedText },
                @variant: ButtonVariant::Primary,
            }
            on(open_subgraph)
        )
    ]
}

/// Resolves the clicked button back up to its owning card (mirrors `widgets::node::drag::find_card`)
/// and enters its nested graph.
fn open_subgraph(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<NodeGraphId>>,
    mut commands: Commands,
) {
    let Some(card) = std::iter::once(activate.entity)
        .chain(parents.iter_ancestors(activate.entity))
        .find(|&e| cards.contains(e))
    else {
        return;
    };
    commands.enter_subgraph(card);
}
