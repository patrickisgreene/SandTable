use bevy::{ecs::system::SystemState, prelude::*};

use crate::{node::NodeRegistry, widgets::node_picker};

pub struct PickNode;

impl Command for PickNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let nodes = {
            let mut registry = SystemState::<NodeRegistry>::new(world);
            registry.get(world).unwrap().iter().collect::<Vec<_>>()
        };

        if let Err(err) = world.spawn_scene(node_picker(nodes)) {
            warn!("Failed to spawn node picker: {err}");
        }
    }
}
