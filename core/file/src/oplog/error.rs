use derive_more::{Display, Error, From};

/// Corruption/IO failures reading or writing an op-log file --
/// `design/file/FileFormat.md`'s "Corruption detection and recovery".
#[derive(Debug, Display, Error, From)]
pub enum OpLogError {
    #[display("io error: {_0}")]
    Io(std::io::Error),
    /// A checksum failure that is *not* the trailing-partial-write case -- a hard error naming
    /// the affected byte offset, never silently skipped.
    #[display("corrupted line at byte offset {offset}: {reason}")]
    #[from(skip)]
    Corrupt { offset: u64, reason: String },
    #[display("unsupported snd file format version {_0}")]
    #[from(skip)]
    UnsupportedFormatVersion(#[error(not(source))] u32),
}
