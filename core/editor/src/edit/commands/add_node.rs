use bevy::{ecs::system::SystemState, prelude::*};
use snd_app::core::{EditorCamera, SubgraphBreadcrumb, WorkspaceHandle};
use snd_file::{
    RawValue, SndContents,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeProperties, NodeRegistry};

use crate::{edit::persistence::GraphWriter, interface::elements::node_card};

pub struct AddNode {
    pub node:         String,
    pub initial_data: Option<snd_file::SndNodeData>,
}

impl Command for AddNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let mut node = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            let data = self.initial_data.as_ref().cloned().unwrap_or_default();
            let Some(node) = registry.get_descriptor(&self.node, &data) else {
                warn!("Unknown node type: {}", self.node);
                return;
            };
            node
        };
        let type_path = node
            .get_represented_type_info()
            .map(|info| info.type_path().to_string())
            .unwrap_or_default();

        // Structured-region boundary nodes cache their owning node's authoritative interface so
        // their ports are correct immediately, including when the boundary is first added after
        // entering an otherwise-empty region.
        {
            let mut state = SystemState::<(
                NodeRegistry,
                Res<SubgraphBreadcrumb>,
                Res<WorkspaceHandle>,
                Res<Assets<SndContents>>,
            )>::new(world);
            let (registry, breadcrumb, workspace, files) = state.get(world).unwrap();
            if let Some(mut boundary) = registry.get_owned_region_boundary(
                &type_path,
                self.initial_data
                    .as_ref()
                    .unwrap_or(&snd_file::SndNodeData::default()),
            ) && let Some(entry) = breadcrumb.0.last()
                && entry.region.as_deref() == Some(boundary.region())
                && let Some(file) = files.get(&workspace.0)
                && let Ok(parent) = file.graph.current_revision_state(entry.parent_graph_id)
                && let Some(parent_data) = parent.nodes.get(&entry.node)
                && let Some(parent_type) = parent
                    .node_meta
                    .get(&entry.node)
                    .and_then(|meta| meta.get("type_path"))
                    .and_then(RawValue::as_str)
                && let Some(regions) = registry.get_owned_graph_regions(parent_type, parent_data)
                && let Some(interface) = regions.region_interface(boundary.region())
            {
                boundary.set_interface(interface);
                let data = registry.to_node_data(boundary.as_node_spec());
                node = registry.get_descriptor(&type_path, &data).unwrap_or(node);
            }
        }

        let is_subgraph = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            state
                .get(world)
                .unwrap()
                .get_subgraph(
                    &type_path,
                    self.initial_data
                        .as_ref()
                        .unwrap_or(&snd_file::SndNodeData::default()),
                )
                .is_some()
        };
        let has_owned_regions = {
            let mut state = SystemState::<NodeRegistry>::new(world);
            state
                .get(world)
                .unwrap()
                .get_owned_graph_regions(
                    &type_path,
                    self.initial_data
                        .as_ref()
                        .unwrap_or(&snd_file::SndNodeData::default()),
                )
                .is_some()
        };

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
            let mut child_attributes = Vec::new();
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            if let Some(mut subgraph) = registry.get_subgraph(
                &type_path,
                self.initial_data
                    .as_ref()
                    .unwrap_or(&snd_file::SndNodeData::default()),
            ) {
                subgraph.set_graph_id(subgraph_id);
                child_attributes.push((
                    snd_file::graph::GRAPH_TYPE_ATTRIBUTE.into(),
                    RawValue::from_string(subgraph.child_graph_type()),
                ));
                child_attributes.extend(subgraph.child_graph_attributes());
                let data = registry.to_node_data(subgraph.as_node_spec());
                node = registry.get_descriptor(&type_path, &data).unwrap_or(node);
            }
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            if let Some(mut file) = world.resource_mut::<Assets<SndContents>>().get_mut(&handle) {
                file.graph.entry(subgraph_id).or_insert_with(Vec::new);
                let mut ops = GraphEditOperations::new();
                for (key, value) in child_attributes {
                    ops.push(GraphEdit::UpdateAttribute(key, value));
                }
                let checksum = file.graph.checksum();
                if let Err(errors) = file.graph.revise(subgraph_id, checksum, ops) {
                    warn!("AddNode: could not initialize child graph metadata: {errors:?}");
                }
            }
        }
        if has_owned_regions {
            let mut region_ids = Vec::new();
            let mut state = SystemState::<NodeRegistry>::new(world);
            let registry = state.get(world).unwrap();
            if let Some(mut regions) = registry.get_owned_graph_regions(
                &type_path,
                self.initial_data
                    .as_ref()
                    .unwrap_or(&snd_file::SndNodeData::default()),
            ) {
                for region in regions.regions().keys() {
                    let graph = snd_file::GraphNodeId::new_v4();
                    if regions.set_region_graph_id(region, graph) {
                        region_ids.push(graph);
                    }
                }
                let data = registry.to_node_data(regions.as_node_spec());
                node = registry.get_descriptor(&type_path, &data).unwrap_or(node);
            }
            let handle = world.resource::<WorkspaceHandle>().0.clone();
            if let Some(mut file) = world.resource_mut::<Assets<SndContents>>().get_mut(&handle) {
                for graph in region_ids {
                    file.graph.entry(graph).or_insert_with(Vec::new);
                }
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
            RawValue::from_string(type_path),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "x".into(),
            RawValue::from_f32(0.0),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "y".into(),
            RawValue::from_f32(0.0),
        ));

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut state) = state.get_mut(world) {
            state.revise(ops);
        }
        state.apply(world);
    }
}
