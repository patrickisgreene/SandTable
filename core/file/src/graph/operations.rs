use std::hash::{BuildHasher, Hash};

use bevy::platform::hash::FixedState;
use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{GraphConflict, GraphEdit, GraphError, GraphLink, GraphNode};
use crate::{GraphNodeId, RawValue};

#[derive(
    Debug,
    PartialEq,
    Clone,
    Hash,
    Default,
    DerefMut,
    Deref,
    Serialize,
    Deserialize
)]
#[serde(bound = "N: Serialize + DeserializeOwned, L: Serialize + DeserializeOwned")]
pub struct GraphEditOperations<N: GraphNode, L: GraphLink> {
    inner: Vec<GraphEdit<N, L>>,
}

impl<N: GraphNode, L: GraphLink> GraphEditOperations<N, L> {
    /// Create an empty operation set without requiring `N`/`L` to implement
    /// `Default` (unlike the derived `Default` impl).
    pub fn new() -> Self { Self { inner: Vec::new() } }

    pub fn checksum(&self) -> u64 { FixedState::default().hash_one(self) }

    pub fn attribute<S: AsRef<str>>(&self, attribute: S) -> Option<&RawValue> {
        for op in self.iter() {
            if let GraphEdit::UpdateAttribute(key, value) = op
                && key == attribute.as_ref()
            {
                return Some(value);
            }
        }
        None
    }

    pub fn merge_into_self(
        mut self,
        second: &mut GraphEditOperations<N, L>,
    ) -> Result<(), GraphError<N, L>> {
        for tag in second.iter() {
            match &tag {
                // If the attribute is updated in the new buffer. Then there is no use waisting space in the old buffer.
                // any Prior Update can be deleted.
                GraphEdit::<N, L>::DeleteAttribute(attr) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        if let GraphEdit::UpdateAttribute(name, _) = x
                            && attr == name
                        {
                            to_remove.push(dex);
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                // If we have updated the attribute value. there is no need to store any old delete/updates from previous versions.
                GraphEdit::UpdateAttribute(name, _) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        match x {
                            GraphEdit::DeleteAttribute(attr)
                            | GraphEdit::UpdateAttribute(attr, _)
                                if name == attr =>
                            {
                                to_remove.push(dex);
                            },
                            _ => {},
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                // If the same node metadata entry is deleted in the new buffer. Then there is no
                // use waisting space in the old buffer. any prior update can be deleted.
                GraphEdit::<N, L>::DeleteNodeMeta(node, key) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        if let GraphEdit::UpdateNodeMeta(other_node, other_key, _) = x
                            && node == other_node
                            && key == other_key
                        {
                            to_remove.push(dex);
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                // If we have updated the node metadata value. there is no need to store any old
                // delete/updates from previous versions.
                GraphEdit::UpdateNodeMeta(node, key, _) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        match x {
                            GraphEdit::DeleteNodeMeta(other_node, other_key)
                            | GraphEdit::UpdateNodeMeta(other_node, other_key, _)
                                if node == other_node && key == other_key =>
                            {
                                to_remove.push(dex);
                            },
                            _ => {},
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                // If the graph node is removed in the new buffer. Then we can remove any Linking, Unlinking, Adding and Metadata edits from the new buffer.
                GraphEdit::<N, L>::RemoveGraphNode(id) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        match x {
                            GraphEdit::AddGraphNode(id2, _) => {
                                if id == id2 {
                                    to_remove.push(dex);
                                }
                            },
                            GraphEdit::LinkGraphNode(first, second, _) => {
                                if first == id || second == id {
                                    to_remove.push(dex);
                                }
                            },
                            GraphEdit::UnlinkGraphNodes(node1, node2)
                                if (node2 == id || node1 == id) =>
                            {
                                to_remove.push(dex);
                            },
                            GraphEdit::UpdateNodeMeta(node, ..)
                            | GraphEdit::DeleteNodeMeta(node, _)
                                if node == id =>
                            {
                                to_remove.push(dex);
                            },
                            _ => {},
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                GraphEdit::UnlinkGraphNodes(node1, node2) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        if let GraphEdit::LinkGraphNode(first, second, _) = x
                            && ((node1 == first && node2 == second)
                                || (node1 == second && node2 == first))
                        {
                            to_remove.push(dex);
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                _ => {},
            }
        }

        self.inner.extend(std::mem::take(&mut second.inner));
        second.inner = self.inner;

        Ok(())
    }

    /// Detect conflicts between this operation set (e.g. a submitted revision)
    /// and a remote operation set. A conflict occurs when both sets target the
    /// same resource — attribute key, node id, or unordered node pair — with
    /// incompatible effects. Values are reported in submission order: the first
    /// payload is from `self`, the second from `remote`.
    pub fn conflicts_with(&self, remote: &GraphEditOperations<N, L>) -> Vec<GraphConflict<N, L>> {
        let mut conflicts = vec![];
        for local in self.iter() {
            for remote_op in remote.iter() {
                if let Some(conflict) = detect_conflict(local, remote_op) {
                    conflicts.push(conflict);
                }
            }
        }
        conflicts
    }
}

fn unordered_pair(a: GraphNodeId, b: GraphNodeId) -> (GraphNodeId, GraphNodeId) {
    if a < b { (a, b) } else { (b, a) }
}

fn detect_conflict<N: GraphNode, L: GraphLink>(
    local: &GraphEdit<N, L>,
    remote: &GraphEdit<N, L>,
) -> Option<GraphConflict<N, L>> {
    use GraphEdit::*;

    match (local, remote) {
        // Attributes.
        (UpdateAttribute(k1, v1), UpdateAttribute(k2, v2)) if k1 == k2 && v1 != v2 => Some(
            GraphConflict::AttributeModified(k1.clone(), v1.clone(), v2.clone()),
        ),
        (UpdateAttribute(k, v), DeleteAttribute(other)) if k == other => {
            Some(GraphConflict::AttributeDeleted(k.clone(), v.clone()))
        },
        (DeleteAttribute(other), UpdateAttribute(k, v)) if k == other => {
            Some(GraphConflict::AttributeDeleted(k.clone(), v.clone()))
        },
        (DeleteAttribute(_), DeleteAttribute(_)) => None,

        // Node metadata.
        (UpdateNodeMeta(n1, k1, v1), UpdateNodeMeta(n2, k2, v2))
            if n1 == n2 && k1 == k2 && v1 != v2 =>
        {
            Some(GraphConflict::NodeMetaModified(
                *n1,
                k1.clone(),
                v1.clone(),
                v2.clone(),
            ))
        },
        (UpdateNodeMeta(n, k, v), DeleteNodeMeta(other_n, other_k))
            if n == other_n && k == other_k =>
        {
            Some(GraphConflict::NodeMetaDeleted(*n, k.clone(), v.clone()))
        },
        (DeleteNodeMeta(other_n, other_k), UpdateNodeMeta(n, k, v))
            if n == other_n && k == other_k =>
        {
            Some(GraphConflict::NodeMetaDeleted(*n, k.clone(), v.clone()))
        },
        (DeleteNodeMeta(..), DeleteNodeMeta(..)) => None,

        // Nodes.
        (AddGraphNode(id1, n1), AddGraphNode(id2, n2)) if id1 == id2 && n1 != n2 => {
            Some(GraphConflict::NodeModified(*id1, n1.clone(), n2.clone()))
        },
        (AddGraphNode(id, n), RemoveGraphNode(other)) if id == other => {
            Some(GraphConflict::NodeRemoved(*id, n.clone()))
        },
        (RemoveGraphNode(other), AddGraphNode(id, n)) if id == other => {
            Some(GraphConflict::NodeRemoved(*id, n.clone()))
        },
        (RemoveGraphNode(_), RemoveGraphNode(_)) => None,

        // Link or unlink against a concurrently removed node.
        (RemoveGraphNode(id), LinkGraphNode(a, b, _)) if a == id || b == id => {
            Some(GraphConflict::NodeMissing(*id))
        },
        (RemoveGraphNode(id), UnlinkGraphNodes(a, b)) if a == id || b == id => {
            Some(GraphConflict::NodeMissing(*id))
        },
        (LinkGraphNode(a, b, _), RemoveGraphNode(id)) if a == id || b == id => {
            Some(GraphConflict::NodeMissing(*id))
        },
        (UnlinkGraphNodes(a, b), RemoveGraphNode(id)) if a == id || b == id => {
            Some(GraphConflict::NodeMissing(*id))
        },

        // Links, compared as unordered node pairs.
        (LinkGraphNode(a1, b1, l1), LinkGraphNode(a2, b2, l2))
            if unordered_pair(*a1, *b1) == unordered_pair(*a2, *b2) && l1 != l2 =>
        {
            Some(GraphConflict::LinkModified(
                *a1,
                *b1,
                l1.clone(),
                l2.clone(),
            ))
        },
        (LinkGraphNode(a1, b1, l1), UnlinkGraphNodes(a2, b2))
            if unordered_pair(*a1, *b1) == unordered_pair(*a2, *b2) =>
        {
            Some(GraphConflict::LinkRemoved(*a1, *b1, l1.clone()))
        },
        (UnlinkGraphNodes(a1, b1), LinkGraphNode(a2, b2, l2))
            if unordered_pair(*a1, *b1) == unordered_pair(*a2, *b2) =>
        {
            Some(GraphConflict::LinkRemoved(*a2, *b2, l2.clone()))
        },
        (UnlinkGraphNodes(..), UnlinkGraphNodes(..)) => None,

        _ => None,
    }
}
