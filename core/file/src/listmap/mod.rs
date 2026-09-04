use std::hash::Hash;

use uuid::Uuid;

mod conflict;
mod database;
mod edit;
mod operations;
mod revision;
mod state;

#[cfg(test)]
mod tests;

pub use conflict::*;
pub use database::*;
pub use edit::*;
pub use operations::*;
pub use revision::*;
pub use state::*;

pub type ListMapId = Uuid;
pub type ListMapRevisionId = Uuid;

pub const DEFAULT_MAX_REVISION_COUNT: u32 = 64;

pub trait ListMapKey: Hash + Clone + PartialEq + Ord {}
impl<T: Hash + Clone + PartialEq + Ord> ListMapKey for T {}

pub trait ListMapValue: Hash + Clone + PartialEq {}
impl<T: Hash + Clone + PartialEq> ListMapValue for T {}

#[derive(Debug, PartialEq, Clone)]
pub enum ListMapError<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    InvalidListMapId(ListMapId),
    InvalidRevisionId(ListMapRevisionId),
    Conflict(Vec<ListMapConflict<K, K2, V>>),
}
