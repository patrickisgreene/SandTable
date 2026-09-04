use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};

use fs4::FileExt;
use uuid::Uuid;

use super::{
    ClientId, Domain, Footer, Header, Index, OpKind, OpLogError, OpRecord, TargetId,
    apply_logical_purge, compress, is_path_compressed, scan,
};
use crate::{
    ai::{ActionId, ActorId},
    lock_path_for,
};

/// One new line to append -- `author`/`domain`/`target`/`kind`, bundled so [`append_many`] can
/// take an arbitrary mix of domains/targets in a single atomic write (a real whole-file save
/// touches many graphs/records at once, not just one).
pub struct OpEntry {
    pub author: ClientId,
    pub actor:  Option<ActorId>,
    pub action: Option<ActionId>,
    pub domain: Domain,
    pub target: TargetId,
    pub kind:   OpKind,
}

/// Appends one `kind` line for `target`/`domain` to the op log at `path` -- a convenience
/// single-target wrapper around [`append_many`]. See its docs for the write strategy/locking.
pub fn append(
    path: &Path,
    author: ClientId,
    domain: Domain,
    target: TargetId,
    kinds: Vec<OpKind>,
) -> Result<(), OpLogError> {
    append_many(
        path,
        kinds
            .into_iter()
            .map(|kind| OpEntry {
                author,
                actor: None,
                action: None,
                domain,
                target: target.clone(),
                kind,
            })
            .collect(),
    )
}

/// Appends every entry in `entries` (creating the file, with a fresh header, if it doesn't exist
/// yet) in one atomic write, then rewrites the trailing Index + footer so every touched target's
/// `version`/`snapshot_offset`/`tail_offsets` stays accurate.
///
/// Read-modify-write of the whole file for this pass -- true O(1) incremental append (seek to
/// end, write just the new line(s), patch the footer in place) is a straightforward follow-on
/// once this is proven correct against real data, not deferred for a hard technical reason. Takes
/// an exclusive lock on `<path>.lock` for the duration, same coordination convention
/// [`crate::writer::SndFileWriter`] already uses.
pub fn append_many(path: &Path, entries: Vec<OpEntry>) -> Result<(), OpLogError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let lock_path = lock_path_for(path);
    let lock_file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)?;
    FileExt::lock(&lock_file)?;

    let result = append_many_locked(path, entries);

    let _ = FileExt::unlock(&lock_file);
    result
}

pub(crate) fn append_many_locked(path: &Path, entries: Vec<OpEntry>) -> Result<(), OpLogError> {
    let (header, existing) = scan(path)?;
    let mut next_seq = existing
        .iter()
        .map(|line| line.record.seq)
        .max()
        .unwrap_or(0)
        + 1;

    let mut all_records: Vec<OpRecord> = existing.into_iter().map(|line| line.record).collect();
    for entry in entries {
        all_records.push(OpRecord::new_attributed(
            next_seq,
            entry.author,
            entry.actor,
            entry.action,
            entry.domain,
            entry.target,
            entry.kind,
        ));
        next_seq += 1;
    }

    // Preserves whatever encoding the file already had -- compression is a stored preference
    // (`design/file/Compression.md`: "no explicit flag", the reader sniffs bytes), never silently
    // flipped by an ordinary write. [`set_compressed`] is the explicit, deliberate way to change
    // it.
    let compressed = is_path_compressed(path)?;
    write_file(path, &header, all_records, compressed)
}

/// Replaces the log with a fresh header and supplied records. Used only for
/// whole-asset saves, whose contract is to persist exactly the supplied
/// materialized contents (including removals), rather than append an edit.
pub(crate) fn replace_many_locked(path: &Path, entries: Vec<OpEntry>) -> Result<(), OpLogError> {
    let records = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            OpRecord::new_attributed(
                index as u64 + 1,
                entry.author,
                entry.actor,
                entry.action,
                entry.domain,
                entry.target,
                entry.kind,
            )
        })
        .collect();
    write_file(path, &Header::default(), records, is_path_compressed(path)?)
}

/// Explicitly switches `path` to (or from) compressed storage -- what the eventual Top Panel File
/// menu toggle (`design/file/Compression.md`) calls. Reads the whole file (transparently
/// decompressing if it's currently compressed), then rewrites it fully in the requested encoding.
/// Full exclusive lock for the duration, same cost class as [`vacuum`]/a compressed save.
pub fn set_compressed(path: &Path, compressed: bool) -> Result<(), OpLogError> {
    let lock_path = lock_path_for(path);
    let lock_file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)?;
    FileExt::lock(&lock_file)?;

    let result = (|| {
        let (header, lines) = scan(path)?;
        let records: Vec<OpRecord> = lines.into_iter().map(|line| line.record).collect();
        write_file(path, &header, records, compressed)
    })();

    let _ = FileExt::unlock(&lock_file);
    result
}

/// Manual-only ("Compact File", `design/app/UserInterface.md`'s Top Panel File menu) --
/// physically reclaims whatever [`apply_logical_purge`] has marked dead across every target,
/// reading the whole file, dropping dead lines, and rewriting header + surviving records + a
/// fresh Index + footer, via the same temp-file + atomic-rename [`write_file`] already uses. Full
/// exclusive lock for the duration -- same cost class as a compressed save
/// (`design/file/Compression.md`), no automatic trigger in v1.
pub fn vacuum(path: &Path) -> Result<(), OpLogError> {
    let lock_path = lock_path_for(path);
    let lock_file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)?;
    FileExt::lock(&lock_file)?;

    let result = vacuum_locked(path);

    let _ = FileExt::unlock(&lock_file);
    result
}

fn vacuum_locked(path: &Path) -> Result<(), OpLogError> {
    let (header, lines) = scan(path)?;

    // The trailing Index line (if the file has one at all -- an empty/missing file has nothing
    // to vacuum) carries every target's current `dead_before`.
    let dead_before: std::collections::BTreeMap<TargetId, u64> = lines
        .iter()
        .rev()
        .find_map(|line| match &line.record.kind {
            OpKind::Index(index) => Some(
                index
                    .entries
                    .iter()
                    .map(|(t, e)| (t.clone(), e.dead_before))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();

    let survivors: Vec<OpRecord> = lines
        .into_iter()
        .filter(|line| {
            let cutoff = dead_before.get(&line.record.target).copied().unwrap_or(0);
            line.offset >= cutoff
        })
        .map(|line| line.record)
        .collect();

    let compressed = is_path_compressed(path)?;
    write_file(path, &header, survivors, compressed)
}

/// Serializes `header` + every record in `records` (in order) + a freshly-rebuilt trailing Index
/// + footer, to a temp file in the same directory, then atomically renames it over `path` -- the
/// same temp-file + rename pattern [`crate::writer::SndFileWriter`] already uses.
///
/// `compressed`: when `true`, the fully-assembled plain-RON body (index/footer included -- the
/// footer's own offset still refers to the *decompressed* byte layout, since that's what every
/// reader works against once it's transparently decompressed the file, per
/// `design/file/Compression.md`) is zstd-compressed as one blob before being written; the
/// temp-file + atomic-rename pattern is unchanged either way.
fn write_file(
    path: &Path,
    header: &Header,
    records: Vec<OpRecord>,
    compressed: bool,
) -> Result<(), OpLogError> {
    // A previous write's own trailing Index line is always superseded by the fresh one this call
    // appends below -- carrying it forward as an ordinary record would leave a stale, orphaned
    // Index line (nothing treats a non-final one as authoritative, but it's dead weight `vacuum`
    // exists specifically to avoid accumulating) on every single save.
    let records: Vec<OpRecord> = records
        .into_iter()
        .filter(|record| !matches!(record.kind, OpKind::Index(_)))
        .collect();

    let mut body = ron::ser::to_string(header).unwrap_or_default().into_bytes();
    body.push(b'\n');

    let mut index = Index::default();
    let mut record_offsets = Vec::with_capacity(records.len());
    for record in &records {
        record_offsets.push(body.len() as u64);
        let line = ron::ser::to_string(record).map_err(|err| OpLogError::Corrupt {
            offset: body.len() as u64,
            reason: format!("failed to re-encode existing record: {err}"),
        })?;
        body.extend_from_slice(line.as_bytes());
        body.push(b'\n');
    }
    for (record, offset) in records.iter().zip(&record_offsets) {
        let entry = index.entry(record.target.clone());
        entry.version += 1;
        match &record.kind {
            OpKind::Snapshot(_) => {
                entry.snapshot_offset = Some(*offset);
                entry.tail_offsets.clear();
            },
            OpKind::Op(_) => entry.tail_offsets.push(*offset),
            OpKind::RevisionMarker { label } => {
                entry.revision_markers.push(super::RevisionMarkerRef {
                    seq:    record.seq,
                    offset: *offset,
                    label:  label.clone(),
                });
            },
            OpKind::ClientRegistration(_) => {},
            OpKind::Index(_) => {},
        }
    }
    apply_logical_purge(&mut index, &records, &record_offsets);

    let index_offset = body.len() as u64;
    let next_seq = records.iter().map(|r| r.seq).max().unwrap_or(0) + 1;
    // The Index line's own author doesn't matter for restore/conflict semantics (it's
    // file-bookkeeping, not a user edit) -- a fresh per-write id is fine rather than threading
    // the writer's `ClientId` all the way through just for this one line.
    let index_record = OpRecord::new(
        next_seq,
        ClientId(Uuid::nil()),
        Domain::Meta,
        TargetId::File,
        OpKind::Index(index),
    );
    let index_line = ron::ser::to_string(&index_record).unwrap_or_default();
    body.extend_from_slice(index_line.as_bytes());
    body.push(b'\n');
    body.extend_from_slice(&Footer { index_offset }.encode());

    // Compression wraps the *entire* assembled body (RON lines, Index line, and SNDX footer
    // alike) as one opaque zstd blob -- on disk, a compressed file's only structure is zstd's own
    // magic bytes at the very start; the real footer only becomes meaningful again once
    // `read_raw` transparently decompresses back to these exact original bytes.
    let body = if compressed { compress(&body)? } else { body };

    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_path = dir.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("snd"),
        Uuid::new_v4()
    ));
    {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(&body)?;
        tmp_file.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}
