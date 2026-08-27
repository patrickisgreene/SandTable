use bevy::prelude::*;
use snd_file::graph::{GraphEdit, GraphEditOperations};
use snd_graph::{NodeGraphId, NodeProperties};

use crate::edit::persistence::GraphWriter;

/// Mirrors every changed card's [`NodeProperties`] into the graph's CRDT storage as a whole-node
/// upsert -- `GraphState::apply`'s `AddGraphNode` arm replaces a node's stored properties
/// wholesale on a repeat id, so re-emitting the same op after any mutation keeps storage in sync
/// regardless of which UI path made the change, rather than tying persistence to any one
/// property-editing observer (`widgets::node::properties`' `on_*_property_changed` observers are
/// the only mutators today, but this doesn't need to know that).
///
/// Skips `is_added()`: `Changed<T>` doesn't distinguish a fresh insert from a real mutation, and
/// this system's very first run (gated on `AppState::Running`, so it never runs during load) sees
/// *every* `NodeProperties` inserted so far -- including `LoadViewedGraph` populating the canvas
/// from what's already on disk -- as newly changed. Writing that straight back through
/// `GraphWriter::revise` would mint a fresh CRDT revision (new id/timestamp, so a new checksum)
/// for data that's already saved, permanently disagreeing with `WorkspaceSaveBaseline` and marking
/// the workspace dirty right after a clean load. Same trap `sync_node_title` already guards
/// against for the title field.
pub(super) fn sync_properties_to_graph(
    cards: Query<(&NodeGraphId, Ref<NodeProperties>), Changed<NodeProperties>>,
    mut writer: GraphWriter,
) {
    for (graph_id, properties) in &cards {
        if properties.is_added() {
            continue;
        }
        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::AddGraphNode(graph_id.0, properties.0.clone()));
        writer.revise(ops);
    }
}
