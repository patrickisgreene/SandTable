use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{GraphEditOperations, GraphNode, GraphRevisionId};
use crate::graph::GraphLink;

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
#[serde(bound = "N: Serialize + DeserializeOwned, L: Serialize + DeserializeOwned")]
pub struct GraphRevision<N: GraphNode, L: GraphLink> {
    pub id:             GraphRevisionId,
    pub datetime:       chrono::DateTime<chrono::Utc>,
    pub modifications:  GraphEditOperations<N, L>,
    /// Database checksum as recorded immediately after this revision was added.
    /// Used to scope conflict detection to revisions submitted after a caller's
    /// last-seen checksum.
    pub checksum_after: u64,
}

impl<N: GraphNode, L: GraphLink> Hash for GraphRevision<N, L> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Exclude `checksum_after` so recorded checksums are stable: the value
        // stored on a revision must not change what later checksum
        // computations produce.
        self.id.hash(state);
        self.datetime.hash(state);
        self.modifications.hash(state);
    }
}
