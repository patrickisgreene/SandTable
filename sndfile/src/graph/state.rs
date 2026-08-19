use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use smol_str::SmolStr;

use super::{GraphEditOperations, GraphError, GraphLink, GraphNode};
use crate::{GraphNodeId, SndData};

#[derive(Debug, PartialEq, Clone, Hash, Serialize, Deserialize)]
#[serde(bound = "N: Serialize + DeserializeOwned, L: Serialize + DeserializeOwned")]
pub struct GraphState<N: GraphNode, L: GraphLink> {
    pub links:      Vec<(GraphNodeId, GraphNodeId, L)>,
    pub nodes:      BTreeMap<GraphNodeId, N>,
    pub attributes: BTreeMap<SmolStr, SndData>,
    pub node_meta:  BTreeMap<GraphNodeId, BTreeMap<SmolStr, SndData>>,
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
}
