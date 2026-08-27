mod input;
mod output;

use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
pub use input::*;
pub use output::*;
use smol_str::SmolStr;
use snd_file::GraphNodeId;

use crate::{
    edit::commands::EditorCommandsExt,
    elements::{NodeGraphId, variables::VariableType},
    graph::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectNodeSpec},
};

/// A node containing another graph stored in the same file. `subgraph_id` is `None` only for the
/// brief instant between `NodeRegistry::get_descriptor`'s initial default-construction and
/// `AddNode` minting the real id a few lines later -- never otherwise observable. `inputs`/
/// `outputs` are this card's own cached view of its nested graph's `SubgraphInput`/
/// `SubgraphOutput` declarations, reflect-path-set directly by
/// `editor::commands::subgraph_support::resync_subgraph_ports` (run once, when exiting the
/// subgraph -- see that function's docs for why not continuously). `name` is set by the card's
/// own standard title-bar rename (`NodeStyle::renamable`, persisted by
/// `widgets::node::title_sync::sync_node_title`) -- there's no bespoke name field here, unlike
/// `VariableInput`/`VariableOutput`.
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
}

fn footer() -> impl SceneList {
    bsn_list![
        (
            @FeathersButton {
                @caption: bsn! { Text("Open \u{2197}") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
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
