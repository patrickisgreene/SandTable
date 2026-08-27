use bevy::{
    ecs::system::SystemState,
    prelude::*,
    reflect::{GetPath, TypePath},
};
use snd_app::core::{EditorCamera, WorkspaceActiveGraph, WorkspaceHandle, WorkspaceViewedGraph};
use snd_file::{
    SndContents, SndData,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeProperties, NodeRegistry};

use crate::{
    edit::persistence::GraphWriter, interface::elements::node_card, nodes::subgraph::Subgraph,
};

pub struct AddNode {
    pub node: String,
}

impl Command for AddNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let mut node = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            let Some(node) = registry.get_descriptor(&self.node, &snd_file::SndNodeData::default())
            else {
                warn!("Unknown node type: {}", self.node);
                return;
            };
            node
        };
        let type_path = node
            .get_represented_type_info()
            .map(|info| info.type_path().to_string())
            .unwrap_or_default();

        // `Subgraph` nodes can only be added at the root graph -- not from inside another
        // subgraph, since nesting is root-only. The node picker already filters `Subgraph` out
        // of its list while a subgraph is open (`PickNode`), this is the backstop for any other
        // call path.
        let is_subgraph = type_path == <Subgraph as TypePath>::type_path();
        if is_subgraph
            && world.resource::<WorkspaceViewedGraph>().0
                != world.resource::<WorkspaceActiveGraph>().0
        {
            warn!("AddNode: Subgraph nodes can only be added at the root graph");
            return;
        }

        let editor_camera = world
            .query_filtered::<Entity, With<EditorCamera>>()
            .single(world)
            .ok();

        let graph_id = snd_file::GraphNodeId::new_v4();

        // A `Subgraph` node needs a *second*, fresh graph id -- for the nested graph it contains,
        // distinct from `graph_id` above (its own identity as a node in the parent graph).
        // Registering an empty entry for it now (rather than waiting for the first edit made
        // inside it) means `EnterSubgraph`/`LoadViewedGraph` can open it immediately even if the
        // user never adds a single node inside. This has to go directly through `Assets`, not
        // `GraphWriter::revise`, since that only ever targets `WorkspaceViewedGraph` -- a
        // different id than the one being minted here.
        if is_subgraph {
            let subgraph_id = snd_file::GraphNodeId::new_v4();
            if let Ok(field) = node.path_mut::<Option<snd_file::GraphNodeId>>("subgraph_id") {
                *field = Some(subgraph_id);
            }
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            if let Some(mut file) = world.resource_mut::<Assets<SndContents>>().get_mut(&handle) {
                file.graph.entry(subgraph_id).or_insert_with(Vec::new);
            }
        }
        let node_data = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            registry.to_node_data(&*node)
        };

        // TODO: Position new cards more thoughtfully (e.g. near the current view center).
        match world.spawn_scene(node_card(&*node, graph_id, 0.0, 0.0)) {
            Ok(mut entity) => {
                // Mirrors what's pushed to the CRDT below -- without this, a card's own
                // `NodeProperties` component stays at its scene default (empty) until the next
                // reload, which is fine for every node type created with empty data today, but
                // breaks `Subgraph`: the Open button needs to read `subgraph_id` off the live
                // card immediately, not after a reload.
                entity.insert(NodeProperties(node_data.clone()));
                if let Some(editor_camera) = editor_camera {
                    entity.insert(UiTargetCamera(editor_camera));
                }
            },
            Err(err) => {
                warn!("Failed to spawn node card: {err}");
                return;
            },
        }

        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::AddGraphNode(graph_id, node_data));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "type_path".into(),
            SndData::String(type_path),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "x".into(),
            0.0_f32.into(),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "y".into(),
            0.0_f32.into(),
        ));

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut state) = state.get_mut(world) {
            state.revise(ops);
        }
        state.apply(world);
    }
}
