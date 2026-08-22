use bevy::{ecs::system::SystemState, prelude::*};

use crate::{
    core::EditorCamera,
    node::NodeRegistry,
    widgets::{NodeProperties, NodeTypePath, NodeWorldPosition, node_card},
};

/// How far a duplicate is offset from its source, so it doesn't spawn directly on top of it.
const DUPLICATE_OFFSET: Vec2 = Vec2::new(30.0, 30.0);

/// Spawns a copy of `node` (a card entity), offset slightly from the original. Reconstructs a
/// fresh `NodeSpec` from the source's `NodeTypePath`/`NodeProperties` via
/// [`NodeRegistry::get_descriptor`], the same way
/// `widgets::node::properties::respawn_card_body` rebuilds a card after a property change --
/// the copy starts with no links, matching `AddNode`'s own behavior for a freshly added node.
pub struct DuplicateNode {
    pub node: Entity,
}

impl Command for DuplicateNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let Some(type_path) = world.get::<NodeTypePath>(self.node).cloned() else {
            warn!("DuplicateNode: source node no longer exists");
            return;
        };
        let properties = world
            .get::<NodeProperties>(self.node)
            .cloned()
            .unwrap_or_default();
        let position = world
            .get::<NodeWorldPosition>(self.node)
            .copied()
            .unwrap_or_default();

        let node = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
                warn!("Unknown node type: {}", type_path.0);
                return;
            };
            node
        };

        let editor_camera = world
            .query_filtered::<Entity, With<EditorCamera>>()
            .single(world)
            .ok();

        let spawn_position = position.0 + DUPLICATE_OFFSET;
        // TODO: persist the duplicated node into the graph's CRDT storage (see AddNode's TODO --
        //       nodes aren't persisted there yet at all).
        match world.spawn_scene(node_card(&*node, spawn_position.x, spawn_position.y)) {
            Ok(mut entity) => {
                if let Some(editor_camera) = editor_camera {
                    entity.insert(UiTargetCamera(editor_camera));
                }
            },
            Err(err) => warn!("Failed to spawn duplicated node card: {err}"),
        }
    }
}
