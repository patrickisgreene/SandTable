use std::collections::BTreeMap;

use bevy::{ecs::system::SystemState, prelude::*};

use crate::{node::NodeRegistry, widgets::node_card};

pub struct AddNode {
    pub node: String,
}

impl Command for AddNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let node = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();

            let Some(node) = registry.get_descriptor(&self.node, &BTreeMap::new()) else {
                warn!("Unknown node type: {}", self.node);
                return;
            };
            node
        };

        // TODO: Position new cards more thoughtfully (e.g. near the current view center) and
        //       persist the node into the graph's CRDT storage.
        if let Err(err) = world.spawn_scene(node_card(&*node, 0.0, 0.0)) {
            warn!("Failed to spawn node card: {err}");
        }
    }
}
