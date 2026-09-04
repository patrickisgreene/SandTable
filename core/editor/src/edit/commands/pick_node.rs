use bevy::{ecs::system::SystemState, prelude::*};
use snd_app::core::{InterfaceCamera, WorkspaceHandle, WorkspaceViewedGraph};
use snd_file::{SndContents, graph::graph_type};
use snd_graph::NodeRegistry;

use crate::{interface::elements::node_picker, widgets::context_menu};

/// Opens the "add node" picker inside a [`context_menu`], anchored at `position` (logical
/// screen pixels -- straight from `Window::cursor_position`).
pub struct PickNode {
    pub position: Vec2,
}

impl Command for PickNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let viewed_graph = world
            .get_resource::<WorkspaceViewedGraph>()
            .and_then(|viewed| viewed.0)
            .zip(
                world
                    .get_resource::<WorkspaceHandle>()
                    .map(|handle| handle.0.clone()),
            )
            .and_then(|(graph, handle)| {
                world
                    .get_resource::<Assets<SndContents>>()
                    .and_then(|assets| assets.get(&handle))
                    .map(|file| {
                        let stage = file
                            .graph
                            .attribute(graph, "stage")
                            .and_then(snd_file::RawValue::as_str)
                            .map(str::to_owned);
                        (graph_type(&file.graph, graph).to_string(), stage)
                    })
            });
        let nodes = {
            let mut registry = SystemState::<NodeRegistry>::new(world);
            let registry = registry.get(world).unwrap();
            registry
                .iter()
                .filter(|node| {
                    let Some((graph_type, stage)) = viewed_graph.as_ref() else {
                        return false;
                    };
                    if graph_type != node.graph_type() {
                        return false;
                    }
                    let tags = node.tags();
                    let required_stage = tags.iter().find_map(|tag| tag.strip_prefix("stage:"));
                    required_stage.is_none()
                        || stage
                            .as_deref()
                            .is_none_or(|stage| required_stage == Some(stage))
                })
                .map(|node| {
                    let data = registry.to_node_data(&*node);
                    (node, data)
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
