use std::hash::Hash;

mod conflict;
mod database;
mod edit;
mod operations;
mod state;

#[cfg(test)]
mod tests;

pub use conflict::*;
pub use database::*;
pub use edit::*;
pub use operations::*;
pub use state::*;

pub trait PropertiesKey: Hash + Clone + PartialEq + Ord {}
impl<T: Hash + Clone + PartialEq + Ord> PropertiesKey for T {}

pub trait PropertiesValue: Hash + Clone + PartialEq {}
impl<T: Hash + Clone + PartialEq> PropertiesValue for T {}

#[derive(Debug, PartialEq, Clone)]
pub enum PropertiesError<K: PropertiesKey, V: PropertiesValue> {
    Conflict(Vec<PropertiesConflict<K, V>>),
}
