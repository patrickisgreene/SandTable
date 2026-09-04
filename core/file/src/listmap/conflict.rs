use smol_str::SmolStr;

use super::{ListMapKey, ListMapValue};
use crate::RawValue;

/// Conflicts detected when a revision is submitted against a stale database
/// checksum. Two concurrent operation sets collide when they target the same
/// resource (entry key or attribute key) with incompatible effects.
///
/// Where a conflict is symmetric the payloads are the two divergent values in
/// submission order: the first comes from the submitted operations, the second
/// from the database.
#[derive(Debug, PartialEq, Clone)]
pub enum ListMapConflict<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    /// The same (map key, entry key) pair was inserted to different values
    /// by both sides.
    EntryModified(K, K2, V, V),
    /// One side inserted a (map key, entry key) pair while the other
    /// removed it.
    EntryRemoved(K, K2, V),
    /// The same attribute was updated to different values by both sides.
    AttributeModified(SmolStr, RawValue, RawValue),
    /// One side updated an attribute while the other deleted it.
    AttributeDeleted(SmolStr, RawValue),
}
