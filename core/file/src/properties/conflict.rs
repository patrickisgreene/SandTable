use super::{PropertiesKey, PropertiesValue};

/// Conflicts detected when a revision is submitted against a stale database
/// checksum. Two concurrent operation sets collide when they target the same
/// resource (entry key or attribute key) with incompatible effects.
///
/// Where a conflict is symmetric the payloads are the two divergent values in
/// submission order: the first comes from the submitted operations, the second
/// from the database.
#[derive(Debug, PartialEq, Clone)]
pub enum PropertiesConflict<K: PropertiesKey, V: PropertiesValue> {
    /// The same key was inserted to different values by both sides.
    EntryModified(K, V, V),
    /// One side inserted a key while the other removed it.
    EntryRemoved(K, V),
}
