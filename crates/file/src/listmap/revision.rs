use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};

use super::{ListMapEditOperations, ListMapKey, ListMapRevisionId, ListMapValue};

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub struct ListMapRevision<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    pub id:             ListMapRevisionId,
    pub datetime:       chrono::DateTime<chrono::Utc>,
    pub modifications:  ListMapEditOperations<K, K2, V>,
    /// Database checksum as recorded immediately after this revision was added.
    /// Used to scope conflict detection to revisions submitted after a caller's
    /// last-seen checksum.
    pub checksum_after: u64,
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> Hash for ListMapRevision<K, K2, V> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Exclude `checksum_after` so recorded checksums are stable: the value
        // stored on a revision must not change what later checksum
        // computations produce.
        self.id.hash(state);
        self.datetime.hash(state);
        self.modifications.hash(state);
    }
}
