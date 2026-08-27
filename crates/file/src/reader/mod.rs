//! Reads a [`SndContents`] file from disk.
//!
//! Reading takes a *shared* OS lock on the same `<file>.lock` sidecar
//! [`FileWriter`] uses. Shared locks don't block each other — any number of
//! readers can hold one at once — they only exclude a writer's exclusive
//! lock while it's mid-write. The lock is only held for the read + decode
//! step; it's released before [`FileReader::read`] returns, so whatever the
//! caller does with the [`SndContents`] it gets back (process it, hold onto
//! it, etc.) doesn't block a writer that shows up afterward.

mod error;
mod reader;

pub use error::SndFileReadError;
pub use reader::SndFileReader;

#[cfg(test)]
mod tests;
