use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::TargetId;

/// A [`super::Index`] entry's record of one still-live `RevisionMarker` line
/// (`design/file/FileFormat.md`'s Index shape).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionMarkerRef {
    pub seq:    u64,
    pub offset: u64,
    pub label:  String,
}

/// One [`super::Index`] entry -- everything needed to read a single target without touching the
/// rest of the file (`design/file/FileFormat.md`'s "Reading the trailing Index").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexEntry {
    /// Monotonic per-target append counter, bumped on every op (including `Snapshot`s) appended
    /// to this target -- the `Value::GraphRef` cache key ("GraphRef caching").
    pub version:          u64,
    /// Byte offset of the latest `Snapshot` line for this target, if any.
    pub snapshot_offset:  Option<u64>,
    /// Ops appended after that snapshot -- read-performance bookkeeping only.
    pub tail_offsets:     Vec<u64>,
    pub revision_markers: Vec<RevisionMarkerRef>,
    /// Bytes before this offset are purge-eligible (`Purge`, not implemented yet -- M4).
    pub dead_before:      u64,
}

impl Default for IndexEntry {
    fn default() -> Self {
        Self {
            version:          0,
            snapshot_offset:  None,
            tail_offsets:     Vec::new(),
            revision_markers: Vec::new(),
            dead_before:      0,
        }
    }
}

/// The trailing `domain: Meta, target: File` op's payload -- maps each live [`TargetId`] to its
/// [`IndexEntry`]. Written as the second-to-last line of the file, pointed to by the fixed
/// [`super::Footer`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Index {
    pub entries: BTreeMap<TargetId, IndexEntry>,
}

impl Index {
    pub fn entry(&mut self, target: TargetId) -> &mut IndexEntry {
        self.entries.entry(target).or_default()
    }
}
