use derive_more::{IsVariant, TryUnwrap, Unwrap};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use smol_str::SmolStr;

use super::{GraphLink, GraphNode};
use crate::{GraphNodeId, RawValue};

#[derive(
    Debug,
    PartialEq,
    Clone,
    Hash,
    Serialize,
    Deserialize,
    TryUnwrap,
    Unwrap,
    IsVariant
)]
#[serde(bound = "N: Serialize + DeserializeOwned, L: Serialize + DeserializeOwned")]
pub enum GraphEdit<N: GraphNode, L: GraphLink> {
    UpdateNodeMeta(GraphNodeId, SmolStr, RawValue),
    DeleteNodeMeta(GraphNodeId, SmolStr),
    DeleteAttribute(SmolStr),
    UpdateAttribute(SmolStr, RawValue),
    AddGraphNode(GraphNodeId, N),
    RemoveGraphNode(GraphNodeId),
    LinkGraphNode(GraphNodeId, GraphNodeId, L),
    UnlinkGraphNodes(GraphNodeId, GraphNodeId),
}

impl<N: GraphNode, L: GraphLink> GraphEdit<N, L> {
    pub fn try_unwrap_delete_attribute_ref(&self) -> Option<&str> {
        match self {
            GraphEdit::DeleteAttribute(data) => Some(data),
            _ => None,
        }
    }

    pub fn try_unwrap_update_attribute_ref(&self) -> Option<(&str, &RawValue)> {
        match self {
            GraphEdit::UpdateAttribute(key, data) => Some((key, data)),
            _ => None,
        }
    }

    pub fn try_unwrap_add_graph_node_ref(&self) -> Option<(GraphNodeId, &N)> {
        match self {
            GraphEdit::AddGraphNode(key, data) => Some((*key, data)),
            _ => None,
        }
    }

    pub fn try_unwrap_remove_graph_node_ref(&self) -> Option<GraphNodeId> {
        match self {
            GraphEdit::RemoveGraphNode(data) => Some(*data),
            _ => None,
        }
    }

    pub fn try_unwrap_link_graph_node_ref(&self) -> Option<(GraphNodeId, GraphNodeId, &L)> {
        match self {
            GraphEdit::LinkGraphNode(node1, node2, data) => Some((*node1, *node2, data)),
            _ => None,
        }
    }

    pub fn try_unwrap_unlink_graph_nodes_ref(&self) -> Option<(GraphNodeId, GraphNodeId)> {
        match self {
            GraphEdit::UnlinkGraphNodes(node1, node2) => Some((*node1, *node2)),
            _ => None,
        }
    }
}
