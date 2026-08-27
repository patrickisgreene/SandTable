/// Errors that can occur while reading a [`SndContents`] file from disk.
#[derive(Debug)]
pub enum SndFileReadError {
    /// A writer currently holds the exclusive lock and `read` was called
    /// with `block: false`.
    Locked,
    Io(std::io::Error),
    Decode(bincode_next::error::DecodeError),
}

impl From<std::io::Error> for SndFileReadError {
    fn from(err: std::io::Error) -> Self { SndFileReadError::Io(err) }
}
