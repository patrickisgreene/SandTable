//! The unified append-only op log format (`design/file/FileFormat.md`): single RON encoding, one
//! log per file spanning every storage domain, a trailing self-describing [`Index`] for O(1)
//! single-target reads, and a fixed binary [`Footer`] pointing at it.
//!
//! [`AnyOp`] carries every domain's edit-operation type in one enum (Graph/Themes/Profiles/
//! Executions/Properties/LinkedFiles, all reusing the same concrete types [`crate::SndContents`] already
//! hardcodes), so different domains' lines genuinely coexist in one physical file, matching
//! FileFormat.md's own framing. [`snd_format::write_snd_contents`]/[`snd_format::read_snd_contents`]
//! bridge a whole in-memory [`crate::SndContents`] to/from this format, one `Snapshot` op per
//! populated target per save -- not yet a faithful op-by-op history (M6's compensating-restore
//! work). [`purge::apply_logical_purge`]/[`writer::vacuum`] implement `design/file/FileFormat.md`'s
//! `Purge`/`Vacuum` split on top of that, and [`compression`] implements `design/file/Compression.md`'s
//! optional whole-file zstd layer (transparent on read via magic-byte sniffing; a stored
//! per-file preference on write, via [`writer::set_compressed`]). The reader, writer, and Bevy
//! asset pipeline all use this module as their sole `.snd` serialization boundary.

mod any_op;
mod client_id;
mod compression;
mod domain;
mod error;
mod footer;
mod header;
mod index;
mod purge;
mod reader;
mod record;
mod restore;
mod snd_format;
mod target;
mod writer;

#[cfg(test)]
mod tests;

pub use any_op::*;
pub use client_id::*;
pub use compression::*;
pub use domain::*;
pub use error::*;
pub use footer::*;
pub use header::*;
pub use index::*;
pub use purge::*;
pub use reader::*;
pub use record::*;
pub use restore::*;
pub use snd_format::*;
pub use target::*;
pub use writer::*;
