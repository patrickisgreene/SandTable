use bevy::{ecs::system::SystemState, prelude::*};
use snd_app::core::{EditorCamera, WorkspaceHandle};
use snd_file::{
    RawValue, SndConnection, SndContents, SndNodeData,
    graph::{GraphEdit, GraphEditOperations, GraphState},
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
        let mut properties = world
            .get::<NodeProperties>(self.node)
            .cloned()
            .unwrap_or_default();
        let position = world
            .get::<NodeWorldPosition>(self.node)
            .copied()
            .unwrap_or_default();

        let (node, cloned_graphs) = {
            let mut state =
                SystemState::<(NodeRegistry, Res<WorkspaceHandle>, Res<Assets<SndContents>>)>::new(
                    world,
                );
            let (registry, workspace, files) = state.get(world).unwrap();
            if registry.get_subgraph(&type_path.0, &properties.0).is_some() {
                warn!(
                    "DuplicateNode: Subgraph duplication is disabled because nested graphs have single ownership"
                );
                return;
            }
            let mut cloned_graphs = Vec::new();
            if let Some(mut regions) = registry.get_owned_graph_regions(&type_path.0, &properties.0)
            {
                let Some(file) = files.get(&workspace.0) else {
                    warn!("DuplicateNode: workspace file is not loaded");
                    return;
                };
                let mut stack = bevy::platform::collections::HashSet::new();
                for (region, source) in regions.regions() {
                    let cloned = match source {
                        Some(source) => clone_graph_tree(
                            file,
                            &registry,
                            source,
                            &mut stack,
                            &mut cloned_graphs,
                        ),
                        None => {
                            let graph = snd_file::GraphNodeId::new_v4();
                            cloned_graphs.push((graph, GraphState::default()));
                            Some(graph)
                        },
                    };
                    let Some(cloned) = cloned else {
                        warn!("DuplicateNode: owned graph cycle or missing child graph");
                        return;
                    };
                    regions.set_region_graph_id(&region, cloned);
                }
                properties.0 = registry.to_node_data(regions.as_node_spec());
            }
            let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
                warn!("Unknown node type: {}", type_path.0);
                return;
            };
            (node, cloned_graphs)
        };

        if !cloned_graphs.is_empty() {
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            let mut contents = world.resource_mut::<Assets<SndContents>>();
            let Some(mut file) = contents.get_mut(&handle) else {
                return;
            };
            for (graph_id, graph) in cloned_graphs {
                file.graph.insert(graph_id, Vec::new());
                if !graph.nodes.is_empty() || !graph.attributes.is_empty() {
                    let checksum = file.graph.checksum();
                    if let Err(errors) =
                        file.graph.revise(graph_id, checksum, graph.as_operations())
                    {
                        warn!("DuplicateNode: could not clone owned graph: {errors:?}");
                        return;
                    }
                }
            }
        }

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
            RawValue::from_string(type_path.0.to_string()),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "x".into(),
            RawValue::from_f32(spawn_position.x),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "y".into(),
            RawValue::from_f32(spawn_position.y),
        ));

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut state) = state.get_mut(world) {
            state.revise(ops);
        }
        state.apply(world);
    }
}

fn clone_graph_tree(
    file: &SndContents,
    registry: &NodeRegistry<'_>,
    source: snd_file::GraphNodeId,
    stack: &mut bevy::platform::collections::HashSet<snd_file::GraphNodeId>,
    output: &mut Vec<(
        snd_file::GraphNodeId,
        GraphState<SndNodeData, SndConnection>,
    )>,
) -> Option<snd_file::GraphNodeId> {
    if !stack.insert(source) {
        return None;
    }
    let mut graph = file.graph.current_revision_state(source).ok()?;
    for (node_id, data) in &mut graph.nodes {
        let type_path = graph
            .node_meta
            .get(node_id)
            .and_then(|meta| meta.get("type_path"))
            .and_then(RawValue::as_str)?;
        if let Some(mut subgraph) = registry.get_subgraph(type_path, data)
            && let Some(child) = subgraph.graph_id()
        {
            let cloned = clone_graph_tree(file, registry, child, stack, output)?;
            subgraph.set_graph_id(cloned);
            *data = registry.to_node_data(subgraph.as_node_spec());
        } else if let Some(mut regions) = registry.get_owned_graph_regions(type_path, data) {
            for (region, child) in regions.regions() {
                let cloned = match child {
                    Some(child) => clone_graph_tree(file, registry, child, stack, output)?,
                    None => {
                        let graph = snd_file::GraphNodeId::new_v4();
                        output.push((graph, GraphState::default()));
                        graph
                    },
                };
                regions.set_region_graph_id(&region, cloned);
            }
            *data = registry.to_node_data(regions.as_node_spec());
        }
    }
    stack.remove(&source);
    let graph_id = snd_file::GraphNodeId::new_v4();
    output.push((graph_id, graph));
    Some(graph_id)
}
