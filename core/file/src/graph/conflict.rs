use smol_str::SmolStr;

use crate::{
    GraphNodeId, RawValue,
    graph::{GraphLink, GraphNode},
};

/// Conflicts detected when a revision is submitted against a stale database
/// checksum. Two concurrent operation sets collide when they target the same
/// resource (attribute key, node id, or unordered node pair) with
/// incompatible effects.
///
/// Where a conflict is symmetric the payloads are the two divergent values in
/// submission order: the first comes from the submitted operations, the second
/// from the database.
#[derive(Debug, PartialEq, Clone)]
pub enum GraphConflict<N: GraphNode, L: GraphLink> {
    /// The same attribute was updated to different values by both sides.
    AttributeModified(SmolStr, RawValue, RawValue),
    /// One side updated an attribute while the other deleted it.
    AttributeDeleted(SmolStr, RawValue),
    /// The same node metadata entry was updated to different values by both sides.
    NodeMetaModified(GraphNodeId, SmolStr, RawValue, RawValue),
    /// One side updated a node metadata entry while the other deleted it.
    NodeMetaDeleted(GraphNodeId, SmolStr, RawValue),
    /// The same node was added concurrently with different data.
    NodeModified(GraphNodeId, N, N),
    /// One side added a node while the other removed it.
    NodeRemoved(GraphNodeId, N),
    /// A link or unlink references a node that was concurrently removed.
    NodeMissing(GraphNodeId),
    /// The same unordered node pair was linked concurrently with different data.
    LinkModified(GraphNodeId, GraphNodeId, L, L),
    /// One side linked an unordered node pair while the other unlinked it.
    LinkRemoved(GraphNodeId, GraphNodeId, L),
}
