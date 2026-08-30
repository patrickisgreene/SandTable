# Compression

How optional compression is implemented on top of `design/file/FileFormat.md`'s RON-only, unified-op-log structure.

## Model: whole-file blob, not streaming

Compression wraps the **entire** RON content as one zstd blob — not per-line or per-chunk. This was chosen deliberately simple over a frame-based/streaming scheme: it directly matches your own framing in REDESIGN.md ("compress the output by default but allow decompressing to read/write the uncompressed RON") — compression is something you toggle for a finished file, not a property every incremental append has to preserve.

### Consequence: compressed saves are full rewrites

Because the whole file is one compressed blob, saving in compressed mode can't just append new op-lines the way `design/file/FileFormat.md`'s uncompressed mode can — it has to decompress, append the new op(s) in memory, recompress, and atomically replace the file (temp-file + rename, same pattern as today's `SndFileWriter`). This is an accepted tradeoff: compressed files are smaller but lose the cheap-incremental-append property; uncompressed files keep it but take more disk space.

## Detection

No explicit flag in the file itself — the reader sniffs the leading bytes (per `design/file/FileFormat.md`): zstd's magic bytes (`0x28 0xB5 0x2F 0xFD`) indicate a compressed file; anything else is read as plain RON text.

## Locking implications

Since a compressed save is a full rewrite, it needs the same exclusive-lock-for-the-whole-operation model today's writer already uses — the concurrency benefit described in `design/file/FileFormat.md` (short per-append locks) only applies to uncompressed files. A workspace expecting frequent concurrent multi-client writes would want to stay uncompressed; compression is better suited to files that are mostly read, or saved by a single client at a time.

## Interaction with the trailing index

`design/file/FileFormat.md`'s trailing index + footer (used for O(1) single-target reads, e.g. `sandtable run --graph` or resolving one `Value::GraphRef`) only helps **uncompressed** files — a compressed file must be fully decompressed before any seeking is possible at all, since the whole thing is one opaque zstd blob. This sharpens the tradeoff already described above: projects opened frequently by short-lived processes (CLI `run`, or GUI `GraphRef` resolution against many graphs) get a real, additional benefit from staying uncompressed beyond the locking concurrency already noted; compression remains the better fit for large, infrequently-reopened or archival files where full-file decompression cost is paid rarely.

## Open questions (not yet decided)

- ~~Which crate~~ — **resolved**: the `zstd` crate (bindings to libzstd), matching the original "the zstd crate" framing literally rather than substituting a pure-Rust alternative. `ruzstd` (already a transitive dependency of `bevy_image`) is confirmed unrelated and not reused — it's pulled in for a different purpose and shouldn't be assumed to cover this format's needs without separately vetting it.
- **Compression level** — no default level chosen yet (zstd exposes a tradeoff between speed and ratio); reasonable to leave as an implementation-time tuning call.
- ~~Where the compressed/plain choice is stored/toggled~~ — **resolved**: a Properties-storage (file-wide) preference, since it's a property of the physical file encoding itself rather than a per-user preference — exposed via the "Compact File"/save flow in `design/app/UserInterface.md`'s Top Panel File menu.
