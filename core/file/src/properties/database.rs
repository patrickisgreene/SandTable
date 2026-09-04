use std::hash::{BuildHasher, Hash, Hasher};

use bevy::platform::hash::FixedState;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use super::{
    PropertiesEditOperations, PropertiesError, PropertiesKey, PropertiesState, PropertiesValue,
};
use crate::RawValue;

/// A global, revision-free CRDT Properties. Profiles and settings are stored in
/// their current form; no revision history is retained. Concurrent writers
/// submit operations against a previously seen database checksum and are
/// rejected with a conflict if another writer has changed the same resource
/// since.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PropertiesDatabase<K: PropertiesKey = SmolStr, V: PropertiesValue = RawValue> {
    checksum: u64,
    state:    PropertiesState<K, V>,
}

impl<K: PropertiesKey, V: PropertiesValue> Hash for PropertiesDatabase<K, V> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Exclude the cached `checksum` field so recomputed checksums are
        // stable and `calculate_checksum` agrees with the stored value.
        self.state.hash(state);
    }
}

impl<K: PropertiesKey, V: PropertiesValue> PropertiesDatabase<K, V> {
    pub fn new() -> PropertiesDatabase<K, V> {
        let state = PropertiesState::default();
        let checksum = FixedState::default().hash_one(&state);
        PropertiesDatabase { checksum, state }
    }

    pub fn checksum(&self) -> u64 { self.checksum }

    pub fn calculate_checksum(&self) -> u64 { FixedState::default().hash_one(self) }

    pub fn state(&self) -> &PropertiesState<K, V> { &self.state }

    pub fn entries(&self) -> &std::collections::BTreeMap<K, V> { &self.state.entries }

    /// Return the value stored for `key`, or `None` if the key was removed or
    /// never inserted.
    pub fn entry(&self, key: &K) -> Option<&V> { self.state.entries.get(key) }

    /// Apply a batch of operations submitted by a caller who last saw the
    /// database at `db_checksum`. If the database has changed since then, the
    /// operations are checked for conflicts against the stored state and
    /// rejected if any are found.
    pub fn apply(
        &mut self,
        db_checksum: u64,
        operations: PropertiesEditOperations<K, V>,
    ) -> Result<(), Vec<PropertiesError<K, V>>> {
        if db_checksum != self.checksum {
            let remote = self.state.as_operations();
            let conflicts = operations.conflicts_with(&remote);
            if !conflicts.is_empty() {
                return Err(vec![PropertiesError::Conflict(conflicts)]);
            }
        }

        self.state.apply(&operations)?;
        self.checksum = self.calculate_checksum();

        Ok(())
    }
}
