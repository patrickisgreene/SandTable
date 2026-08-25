use bevy::{ecs::system::SystemState, prelude::*};

use crate::{
    app::core::InterfaceCamera,
    graph::{NodeRegistry, NodeStyle},
    interface::elements::{NodeProperties, NodeTypePath, node_context_menu},
    widgets::context_menu,
};

/// Opens a node header's right-click menu (Duplicate/Delete/Pull target/Push target) inside a
/// [`context_menu`], anchored at `position` (logical screen pixels -- straight from
/// `Window::cursor_position`) and acting on `node` (the card entity that was right-clicked).
/// Mirrors `PickNode`.
pub struct OpenNodeContextMenu {
    pub position: Vec2,
    pub node:     Entity,
}

impl Command for OpenNodeContextMenu {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let interface_camera = world
            .query_filtered::<Entity, With<InterfaceCamera>>()
            .single(world)
            .ok();

        // Reconstruct the node's own `NodeSpec` (the same way `DuplicateNode`/`respawn_body` do)
        // just to read its `NodeStyle::{pull,push}_targetable` -- those decide whether this
        // menu's "Pull target"/"Push target" rows even make sense for this node type. Default to
        // showing both if the source node's card has somehow already gone away.
        let NodeStyle {
            pull_targetable,
            push_targetable,
            ..
        } = world
            .get::<NodeTypePath>(self.node)
            .cloned()
            .map(|type_path| {
                let properties = world
                    .get::<NodeProperties>(self.node)
                    .cloned()
                    .unwrap_or_default();
                let mut state = SystemState::<NodeRegistry>::new(world);
                let registry = state.get(world).unwrap();
                registry
                    .get_descriptor(&type_path.0, &properties.0)
                    .map(|node| node.style())
                    .unwrap_or_default()
            })
            .unwrap_or_default();

        match world.spawn_scene(context_menu(
            self.position,
            bsn_list![(
                node_context_menu(self.node, pull_targetable, push_targetable)
                BoxShadow({
                    vec![ShadowStyle {
                        color:         Color::BLACK.with_alpha(0.5),
                        x_offset:      px(0),
                        y_offset:      px(10),
                        spread_radius: px(-6),
                        blur_radius:   px(20),
                    }]
                })
            )],
        )) {
            Ok(mut entity) => {
                if let Some(interface_camera) = interface_camera {
                    entity.insert(UiTargetCamera(interface_camera));
                }
            },
            Err(err) => warn!("Failed to spawn node context menu: {err}"),
        }
    }
}
