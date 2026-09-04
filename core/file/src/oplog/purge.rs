use std::collections::BTreeMap;

use super::{Index, OpKind, OpRecord, TargetId};

/// The retention window: the last 100 snapshots per target -- `design/file/FileFormat.md`'s firm
/// v1 default ("nothing about the design depends on this exact number, so revisiting it is a
/// config change, not a redesign").
///
/// FileFormat.md phrases this as "100 *revisions*" bounded by `RevisionMarker`-delimited
/// generations, which assumes the finer-grained incremental op history M6 adds. Until then, every
/// save writes one whole-state `Snapshot` per target (`oplog::snd_format`) rather than an
/// incremental batch, so "revision" maps onto "snapshot" here: once a target has appeared as a
/// `Snapshot` more than [`RETENTION_CAP`] times across the file's history, everything before its
/// `RETENTION_CAP`-th-most-recent snapshot becomes purge-eligible. This composes cleanly once M6
/// lands real per-op history -- the cap just starts counting `RevisionMarker`s instead.
pub const RETENTION_CAP: usize = 100;

/// Checked on every save, O(1) relative to file size (just a scan of this save's own record list,
/// already in memory) -- advances each target's `dead_before` past everything older than its
/// `RETENTION_CAP`-th-most-recent `Snapshot`, without touching any other target's data or
/// removing anything from `index` itself. Physically reclaiming those now-dead bytes is
/// [`super::vacuum`]'s job, not this one's -- `design/file/FileFormat.md`'s "Purge: bounding
/// history depth, cheaply" vs. `Vacuum`'s cost split.
pub fn apply_logical_purge(index: &mut Index, records: &[OpRecord], offsets: &[u64]) {
    let mut snapshot_offsets: BTreeMap<TargetId, Vec<u64>> = BTreeMap::new();
    for (record, &offset) in records.iter().zip(offsets) {
        if matches!(record.kind, OpKind::Snapshot(_)) {
            snapshot_offsets
                .entry(record.target.clone())
                .or_default()
                .push(offset);
        }
    }

    for (target, offsets) in snapshot_offsets {
        // Audit history is lifetime-retained until `AiEdit::ClearAudit` replaces it explicitly.
        if target == TargetId::AiAudit {
            continue;
        }
        if offsets.len() <= RETENTION_CAP {
            continue;
        }
        let cutoff = offsets[offsets.len() - RETENTION_CAP];
        if let Some(entry) = index.entries.get_mut(&target) {
            entry.dead_before = entry.dead_before.max(cutoff);
        }
    }
}
