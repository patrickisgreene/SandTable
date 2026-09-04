use std::hash::Hash;

use bevy::reflect::{Reflect, TypePath};
use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;

mod conflict;
mod database;
mod edit;
mod label;
mod operations;
mod revision;
mod state;

#[cfg(test)]
mod tests;

pub use conflict::*;
pub use database::*;
pub use edit::*;
pub use label::*;
pub use operations::*;
pub use revision::*;
pub use state::*;

pub type GraphId = Uuid;
pub type GraphRevisionId = Uuid;

pub const DEFAULT_MAX_REVISION_COUNT: u32 = 64;

pub trait GraphNode: Reflect + Hash + Clone + PartialEq {}
impl<T: Reflect + Hash + Clone + PartialEq> GraphNode for T {}

pub trait GraphLink:
    Reflect + TypePath + Hash + Clone + PartialEq + Send + Sync + Serialize + DeserializeOwned
{
}
impl<T: Reflect + TypePath + Hash + Clone + PartialEq + Send + Sync + Serialize + DeserializeOwned>
    GraphLink for T
{
}

#[derive(Debug, PartialEq, Clone)]
pub enum GraphError<N: GraphNode, L: GraphLink> {
    InvalidGraphId(GraphId),
    InvalidNodeId(crate::GraphNodeId),
    InvalidRevisionId(GraphRevisionId),
    Conflict(Vec<GraphConflict<N, L>>),
}
