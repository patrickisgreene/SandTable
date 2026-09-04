use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use smol_str::SmolStr;

use super::{GraphEditOperations, GraphError, GraphLink, GraphNode};
use crate::{GraphNodeId, RawValue};

#[derive(Debug, PartialEq, Clone, Hash, Serialize, Deserialize)]
#[serde(bound = "N: Serialize + DeserializeOwned, L: Serialize + DeserializeOwned")]
pub struct GraphState<N: GraphNode, L: GraphLink> {
    pub links:      Vec<(GraphNodeId, GraphNodeId, L)>,
    pub nodes:      BTreeMap<GraphNodeId, N>,
    pub attributes: BTreeMap<SmolStr, RawValue>,
    pub node_meta:  BTreeMap<GraphNodeId, BTreeMap<SmolStr, RawValue>>,
}

impl<N: GraphNode, L: GraphLink> Default for GraphState<N, L> {
    fn default() -> Self {
        Self {
            links:      Default::default(),
            nodes:      Default::default(),
            attributes: Default::default(),
            node_meta:  Default::default(),
        }
    }
}

impl<N: GraphNode, L: GraphLink> GraphState<N, L> {
    pub fn apply(
        &mut self,
        operations: &GraphEditOperations<N, L>,
    ) -> Result<(), Vec<GraphError<N, L>>> {
        let mut errors = vec![];
        for operation in operations.iter() {
            match operation {
                super::GraphEdit::DeleteAttribute(attribute) => {
                    self.attributes.remove(attribute);
                },
                super::GraphEdit::UpdateAttribute(attribute, graph_attribute_value) => {
                    self.attributes
                        .insert(attribute.clone(), graph_attribute_value.clone());
                },
                super::GraphEdit::DeleteNodeMeta(node, key) => {
                    if let Some(meta) = self.node_meta.get_mut(node) {
                        meta.remove(key);
                        if meta.is_empty() {
                            self.node_meta.remove(node);
                        }
                    }
                },
                super::GraphEdit::UpdateNodeMeta(node, key, data) => {
                    if let Some(meta) = self.node_meta.get_mut(node) {
                        meta.insert(key.clone(), data.clone());
                    } else {
                        let mut node_meta_map = BTreeMap::default();
                        node_meta_map.insert(key.clone(), data.clone());
                        self.node_meta.insert(*node, node_meta_map);
                    }
                },
                super::GraphEdit::AddGraphNode(uuid, data) => {
                    self.nodes.insert(*uuid, data.clone());
                },
                super::GraphEdit::RemoveGraphNode(uuid) => {
                    self.nodes.remove(uuid);
                    self.node_meta.remove(uuid);
                    let mut to_delete = vec![];
                    for (dex, (first, second, _)) in self.links.iter().enumerate() {
                        if first == uuid || second == uuid {
                            to_delete.push(dex);
                        }
                    }
                    to_delete.into_iter().rev().for_each(|x| {
                        self.links.remove(x);
                    });
                },
                super::GraphEdit::LinkGraphNode(first, second, data) => {
                    let first_missing = !self.nodes.contains_key(first);
                    let second_missing = !self.nodes.contains_key(second);
                    if first_missing {
                        errors.push(GraphError::InvalidNodeId(*first));
                    }
                    if second_missing {
                        errors.push(GraphError::InvalidNodeId(*second));
                    }
                    if !first_missing && !second_missing {
                        self.links.push((*first, *second, data.clone()));
                    }
                },
                super::GraphEdit::UnlinkGraphNodes(uuid, uuid1) => {
                    self.links.retain(|(first, second, _)| {
                        !((first == uuid && second == uuid1) || (first == uuid1 && second == uuid))
                    });
                },
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Reconstructs the current state as an operation batch that would reproduce it from an
    /// empty state -- mirrors `properties::PropertiesState::as_operations`'s own doc comment;
    /// used the same way here to seed a single synthetic revision from a `Snapshot` line
    /// (`oplog`) rather than replaying full history.
    pub fn as_operations(&self) -> GraphEditOperations<N, L> {
        let mut operations = GraphEditOperations::new();
        for (id, node) in &self.nodes {
            operations.push(super::GraphEdit::AddGraphNode(*id, node.clone()));
        }
        for (from, to, link) in &self.links {
            operations.push(super::GraphEdit::LinkGraphNode(*from, *to, link.clone()));
        }
        for (key, value) in &self.attributes {
            operations.push(super::GraphEdit::UpdateAttribute(
                key.clone(),
                value.clone(),
            ));
        }
        for (node, meta) in &self.node_meta {
            for (key, value) in meta {
                operations.push(super::GraphEdit::UpdateNodeMeta(
                    *node,
                    key.clone(),
                    value.clone(),
                ));
            }
        }
        operations
    }

    /// Computes the op batch that, applied to `self` (the current state), transforms it into
    /// `target` (e.g. an earlier revision's state) -- `design/app/Revisions.md`'s compensating
    /// restore: new forward-only ops that undo prior changes, never a rewind/deletion of history.
    /// Not necessarily the minimal possible batch (e.g. removing a node doesn't suppress the
    /// `DeleteNodeMeta`s for it that `apply` would make redundant anyway), but always a correct
    /// one -- and, crucially, ordered so [`super::GraphDatabase::revise`]'s own
    /// `validate_ops` (which checks node references are valid *at that point in the batch*) never
    /// sees a dangling reference: nodes are (re)added before anything links to them, links are
    /// torn down before the nodes they touch are removed.
    pub fn diff(&self, target: &GraphState<N, L>) -> GraphEditOperations<N, L> {
        let mut ops = GraphEditOperations::new();

        // 1. (Re)add/update every node `target` has that `self` is missing or differs on.
        for (id, node) in &target.nodes {
            if self.nodes.get(id) != Some(node) {
                ops.push(super::GraphEdit::AddGraphNode(*id, node.clone()));
            }
        }
        // 2. Unlink anything `self` has that `target` doesn't -- before any node removal below,
        //    so both endpoints still exist when `validate_ops` checks this op.
        for link in &self.links {
            if !target.links.contains(link) {
                ops.push(super::GraphEdit::UnlinkGraphNodes(link.0, link.1));
            }
        }
        // 3. Link anything `target` has that `self` doesn't -- both endpoints already exist,
        //    added in step 1 if they're new.
        for link in &target.links {
            if !self.links.contains(link) {
                ops.push(super::GraphEdit::LinkGraphNode(
                    link.0,
                    link.1,
                    link.2.clone(),
                ));
            }
        }
        // 4. Remove nodes `self` has that `target` doesn't -- safe now, every link touching them
        //    was already explicitly unlinked in step 2 (and `apply` would clean up any stragglers
        //    regardless).
        for id in self.nodes.keys() {
            if !target.nodes.contains_key(id) {
                ops.push(super::GraphEdit::RemoveGraphNode(*id));
            }
        }
        // 5. Attributes.
        for (key, value) in &target.attributes {
            if self.attributes.get(key) != Some(value) {
                ops.push(super::GraphEdit::UpdateAttribute(
                    key.clone(),
                    value.clone(),
                ));
            }
        }
        for key in self.attributes.keys() {
            if !target.attributes.contains_key(key) {
                ops.push(super::GraphEdit::DeleteAttribute(key.clone()));
            }
        }
        // 6. Node meta.
        for (node, meta) in &target.node_meta {
            for (key, value) in meta {
                let current = self.node_meta.get(node).and_then(|m| m.get(key));
                if current != Some(value) {
                    ops.push(super::GraphEdit::UpdateNodeMeta(
                        *node,
                        key.clone(),
                        value.clone(),
                    ));
                }
            }
        }
        for (node, meta) in &self.node_meta {
            for key in meta.keys() {
                let target_has = target
                    .node_meta
                    .get(node)
                    .map(|m| m.contains_key(key))
                    .unwrap_or(false);
                if !target_has {
                    ops.push(super::GraphEdit::DeleteNodeMeta(*node, key.clone()));
                }
            }
        }

        ops
    }
}
