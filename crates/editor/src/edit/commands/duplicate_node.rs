use bevy::{ecs::system::SystemState, prelude::*};
use snd_app::core::EditorCamera;
use snd_file::{
    SndData,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeProperties, NodeRegistry, NodeTypePath};

use crate::{
    edit::persistence::GraphWriter,
    interface::elements::{NodeWorldPosition, node_card},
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

        let graph_id = snd_file::GraphNodeId::new_v4();
        let spawn_position = position.0 + DUPLICATE_OFFSET;
        match world.spawn_scene(node_card(
            &*node,
            graph_id,
            spawn_position.x,
            spawn_position.y,
        )) {
            Ok(mut entity) => {
                // `node_card` always inserts an empty `NodeProperties::default()` -- overwrite it
                // with the source's, same as `properties` above (used to reconstruct `node`
                // itself) already carries, so the duplicate keeps the source's property values
                // rather than reverting to its type's defaults.
                entity.insert(properties.clone());
                if let Some(editor_camera) = editor_camera {
                    entity.insert(UiTargetCamera(editor_camera));
                }
            },
            Err(err) => {
                warn!("Failed to spawn duplicated node card: {err}");
                return;
            },
        }

        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::AddGraphNode(graph_id, properties.0));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "type_path".into(),
            SndData::String(type_path.0.to_string()),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "x".into(),
            spawn_position.x.into(),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "y".into(),
            spawn_position.y.into(),
        ));

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut state) = state.get_mut(world) {
            state.revise(ops);
        }
        state.apply(world);
    }
}
