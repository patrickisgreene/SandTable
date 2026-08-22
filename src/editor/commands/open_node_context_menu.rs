use bevy::prelude::*;

use crate::{
    core::InterfaceCamera,
    widgets::{context_menu, node_context_menu},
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

        match world.spawn_scene(context_menu(
            self.position,
            bsn_list![(
                node_context_menu(self.node)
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
