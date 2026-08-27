use bevy::{ecs::system::SystemState, prelude::*, reflect::TypePath};
use snd_app::core::{InterfaceCamera, WorkspaceActiveGraph, WorkspaceViewedGraph};
use snd_graph::NodeRegistry;

use crate::{interface::elements::node_picker, nodes::subgraph::Subgraph, widgets::context_menu};

/// Opens the "add node" picker inside a [`context_menu`], anchored at `position` (logical
/// screen pixels -- straight from `Window::cursor_position`).
pub struct PickNode {
    pub position: Vec2,
}

impl Command for PickNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        // `Subgraph` nodes are root-only -- offering one while a subgraph is open would let the
        // user create nesting the rest of this feature doesn't support (see `AddNode`'s matching
        // guard for the same restriction on any other call path).
        let viewing_root = world.resource::<WorkspaceViewedGraph>().0
            == world.resource::<WorkspaceActiveGraph>().0;
        let subgraph_path = <Subgraph as TypePath>::type_path();

        let nodes = {
            let mut registry = SystemState::<NodeRegistry>::new(world);
            registry
                .get(world)
                .unwrap()
                .iter()
                .filter(|node| {
                    viewing_root
                        || node
                            .get_represented_type_info()
                            .map(|info| info.type_path())
                            != Some(subgraph_path)
                })
                .collect::<Vec<_>>()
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
