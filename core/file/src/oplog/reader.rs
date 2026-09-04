use std::path::Path;

use bevy::prelude::warn;

use super::{FOOTER_LEN, Footer, Header, OpKind, OpLogError, OpRecord, TargetId, read_raw};

/// One successfully-parsed, checksum-verified line, with the byte offset it started at (used to
/// build/consult the trailing Index).
pub struct LoadedLine {
    pub offset: u64,
    pub record: OpRecord,
}

/// Reads every line in `path`, tolerating a trailing incomplete line (crash-mid-append recovery)
/// but treating any earlier corrupt/unparseable/checksum-mismatched line as a hard error --
/// `design/file/FileFormat.md`'s "Corruption detection and recovery". Returns the header plus
/// every successfully-verified op line (including the trailing Index line -- this is "every line
/// in the file", not "every domain op"; callers wanting just one target's real ops should use
/// [`read_target`], which already filters the Index line out by `target`), in file order.
///
/// This is the full linear scan fallback -- and, for this pass, the only read path (the
/// footer/Index-assisted single-target read described in FileFormat.md is a straightforward
/// follow-on once this scan is proven correct).
pub fn scan(path: &Path) -> Result<(Header, Vec<LoadedLine>), OpLogError> {
    let bytes = read_raw(path)?;
    scan_bytes(&bytes)
}

/// The byte-backed counterpart of [`scan`], used by Bevy after its asset
/// reader has already performed lock-coordinated I/O.
pub fn scan_bytes(bytes: &[u8]) -> Result<(Header, Vec<LoadedLine>), OpLogError> {
    if bytes.is_empty() {
        return Ok((Header::default(), Vec::new()));
    }

    // Line 1 is the header; everything after it up to (and possibly including, if it doesn't
    // parse as a valid record) a final partial line is op records. The footer, if present, is
    // the trailing FOOTER_LEN raw bytes and is never itself a line -- exclude it from line
    // splitting entirely so it's never mistaken for a truncated final line.
    let body = if bytes.len() >= FOOTER_LEN
        && Footer::decode(&bytes[bytes.len() - FOOTER_LEN..]).is_some()
    {
        &bytes[..bytes.len() - FOOTER_LEN]
    } else {
        &bytes[..]
    };

    let mut offset: u64 = 0;
    let mut lines = body.split(|&b| b == b'\n').peekable();

    let Some(header_bytes) = lines.next() else {
        return Ok((Header::default(), Vec::new()));
    };
    let header: Header = ron::de::from_bytes(header_bytes).map_err(|err| OpLogError::Corrupt {
        offset,
        reason: format!("header line: {err}"),
    })?;
    if header.format_version != super::CURRENT_FORMAT_VERSION {
        return Err(OpLogError::UnsupportedFormatVersion(header.format_version));
    }
    offset += header_bytes.len() as u64 + 1;

    let mut records = Vec::new();
    while let Some(line) = lines.next() {
        let is_last = lines.peek().is_none();
        if line.is_empty() && is_last {
            // Trailing newline at end of file, not a truncated record -- not an error.
            break;
        }
        match ron::de::from_bytes::<OpRecord>(line) {
            Ok(record) if record.verify() => {
                records.push(LoadedLine { offset, record });
            },
            Ok(_) | Err(_) if is_last => {
                warn!(
                    "oplog::scan: recovered from an incomplete/corrupt trailing write, discarded \
                     {} bytes at offset {offset}",
                    line.len()
                );
                break;
            },
            Ok(_) => {
                return Err(OpLogError::Corrupt {
                    offset,
                    reason: "checksum mismatch".into(),
                });
            },
            Err(err) => {
                return Err(OpLogError::Corrupt {
                    offset,
                    reason: err.to_string(),
                });
            },
        }
        offset += line.len() as u64 + 1;
    }

    Ok((header, records))
}

/// Reads just `target`'s own lines out of `path` -- attempts the footer/Index-assisted path
/// first (O(1) seek, per FileFormat.md), falling back to [`scan`] whenever the footer/Index
/// doesn't check out, exactly as FileFormat.md's "Resilience to hand-editing" describes. A target
/// with no ops yet returns an empty `Vec`, not an error.
///
/// Both paths return the same thing: the target's latest `Snapshot` (if any) plus every `Op`
/// after it -- never *every* historical `Snapshot` line a target has accumulated across several
/// saves. A `Snapshot`'s reconstructed operations (`GraphState::as_operations` and friends) only
/// emit `Insert`s for what's currently present, never explicit deletions, so naively replaying
/// several historical snapshots in sequence would silently resurrect anything deleted between
/// them.
pub fn read_target(path: &Path, target: &TargetId) -> Result<Vec<OpRecord>, OpLogError> {
    if let Some(records) = try_read_target_via_index(path, target)? {
        return Ok(records);
    }
    let (_, lines) = scan(path)?;
    let mut matching: Vec<OpRecord> = lines
        .into_iter()
        .filter(|line| &line.record.target == target)
        .map(|line| line.record)
        .collect();
    if let Some(last_snapshot) = matching
        .iter()
        .rposition(|record| matches!(record.kind, OpKind::Snapshot(_)))
    {
        matching.drain(..last_snapshot);
    }
    Ok(matching)
}

/// The O(1) path: footer -> Index line -> this target's `snapshot_offset`/`tail_offsets`. `Ok(None)`
/// (not an error) whenever the footer/Index itself doesn't check out -- the caller falls back to
/// [`scan`] in that case, per "Resilience to hand-editing".
fn try_read_target_via_index(
    path: &Path,
    target: &TargetId,
) -> Result<Option<Vec<OpRecord>>, OpLogError> {
    let bytes = read_raw(path)?;
    if bytes.len() < FOOTER_LEN {
        return Ok(None);
    }
    let Some(footer) = Footer::decode(&bytes[bytes.len() - FOOTER_LEN..]) else {
        return Ok(None);
    };
    let index_start = footer.index_offset as usize;
    if index_start >= bytes.len() - FOOTER_LEN {
        return Ok(None);
    }
    let index_line_end = bytes[index_start..bytes.len() - FOOTER_LEN]
        .iter()
        .position(|&b| b == b'\n')
        .map(|pos| index_start + pos)
        .unwrap_or(bytes.len() - FOOTER_LEN);
    let Ok(index_record) = ron::de::from_bytes::<OpRecord>(&bytes[index_start..index_line_end])
    else {
        return Ok(None);
    };
    if !index_record.verify() {
        return Ok(None);
    }
    let OpKind::Index(index) = &index_record.kind else {
        return Ok(None);
    };
    let Some(entry) = index.entries.get(target) else {
        return Ok(Some(Vec::new()));
    };

    let mut records = Vec::new();
    for &line_offset in entry
        .snapshot_offset
        .iter()
        .chain(entry.tail_offsets.iter())
    {
        let start = line_offset as usize;
        if start >= bytes.len() {
            return Ok(None);
        }
        let end = bytes[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|pos| start + pos)
            .unwrap_or(bytes.len());
        let Ok(record) = ron::de::from_bytes::<OpRecord>(&bytes[start..end]) else {
            return Ok(None);
        };
        if !record.verify() {
            return Ok(None);
        }
        records.push(record);
    }
    Ok(Some(records))
}
