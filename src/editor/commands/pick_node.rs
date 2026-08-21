use bevy::{ecs::system::SystemState, prelude::*};

use crate::{
    core::InterfaceCamera,
    node::NodeRegistry,
    widgets::{context_menu, node_picker},
};

/// Opens the "add node" picker inside a [`context_menu`], anchored at `position` (logical
/// screen pixels -- straight from `Window::cursor_position`).
pub struct PickNode {
    pub position: Vec2,
}

impl Command for PickNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let nodes = {
            let mut registry = SystemState::<NodeRegistry>::new(world);
            registry.get(world).unwrap().iter().collect::<Vec<_>>()
        };

        let interface_camera = world
            .query_filtered::<Entity, With<InterfaceCamera>>()
            .single(world)
            .ok();

        match world.spawn_scene(context_menu(
            self.position,
            bsn_list![(
                node_picker(nodes)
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
            Err(err) => warn!("Failed to spawn node picker: {err}"),
        }
    }
}
