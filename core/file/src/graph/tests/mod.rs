//! Unit tests for the CRDT graph module.

use chrono::Utc;

use super::*;
use crate::{GraphNodeId, RawValue};

mod apply;
mod conflicts;
mod database;
mod operations;

type NodeData = usize;
type LinkData = ();

fn ops(edits: Vec<GraphEdit<NodeData, LinkData>>) -> GraphEditOperations<NodeData, LinkData> {
    let mut operations = GraphEditOperations::default();
    operations.extend(edits);
    operations
}

fn empty_ops() -> GraphEditOperations<NodeData, LinkData> { ops(vec![]) }

fn graph_id() -> GraphId { GraphId::new_v4() }

fn node_id() -> GraphNodeId { GraphNodeId::new_v4() }

fn revision_id() -> GraphRevisionId { GraphRevisionId::new_v4() }

fn add_node(id: GraphNodeId, data: NodeData) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::AddGraphNode(id, data)
}

fn remove_node(id: GraphNodeId) -> GraphEdit<NodeData, LinkData> { GraphEdit::RemoveGraphNode(id) }

fn link(a: GraphNodeId, b: GraphNodeId) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::LinkGraphNode(a, b, ())
}

fn unlink(a: GraphNodeId, b: GraphNodeId) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::UnlinkGraphNodes(a, b)
}

fn update_attr(key: &str, value: RawValue) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::UpdateAttribute(key.into(), value)
}

fn delete_attr(key: &str) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::DeleteAttribute(key.into())
}

fn update_meta(node: GraphNodeId, key: &str, value: RawValue) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::UpdateNodeMeta(node, key.into(), value)
}

fn delete_meta(node: GraphNodeId, key: &str) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::DeleteNodeMeta(node, key.into())
}

fn db_with_graph() -> (GraphDatabase<NodeData, LinkData>, GraphId) {
    let mut db = GraphDatabase::default();
    let graph = graph_id();
    db.insert(graph, vec![]);
    (db, graph)
}

fn seed_revision(
    db: &mut GraphDatabase<NodeData, LinkData>,
    graph: GraphId,
    edits: Vec<GraphEdit<NodeData, LinkData>>,
) -> GraphRevisionId {
    let id = revision_id();
    let mut modifications = GraphEditOperations::default();
    modifications.extend(edits);
    {
        let revisions = db.graph_revisions_mut(graph).unwrap();
        revisions.push(GraphRevision {
            id,
            datetime: Utc::now(),
            modifications,
            checksum_after: 0,
        });
    }
    let checksum = db.calculate_checksum();
    db.graph_revisions_mut(graph)
        .unwrap()
        .last_mut()
        .unwrap()
        .checksum_after = checksum;
    id
}
