//! Writes CRDT edits to a [`SndContents`] file on disk.
//!
//! Reading is handled elsewhere (e.g. Bevy's asset loader). [`FileWriter`]
//! only needs to get edits onto disk safely when many clients (other
//! threads, other processes) may be writing to the same file at once: it
//! serializes writers with an OS file lock and never leaves a
//! partially-written file behind for a concurrent reader to see.

mod edit;
mod error;
mod merge;
mod writer;

#[cfg(test)]
mod tests;

pub use edit::SndFileEdit;
pub use error::SndFileWriteError;
pub use merge::{
    ConflictResolution, SndConflictResolutions, SndSaveConflicts, SndSaveResult, SndStoreChecksums,
};
pub use writer::SndFileWriter;
