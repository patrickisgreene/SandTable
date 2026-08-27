use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
};

use fs4::FileExt;

use crate::{SndContents, SndFileReadError, lock_path_for};

/// Reads a [`SndContents`] file at a fixed path.
///
/// A file that doesn't exist yet reads as `SndContents::default()`,
/// mirroring what [`FileWriter`] treats as its own starting point before a
/// first write, rather than erroring.
#[derive(Debug, Clone)]
pub struct SndFileReader {
    pub(crate) path:      PathBuf,
    pub(crate) lock_path: PathBuf,
}

impl SndFileReader {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let lock_path = lock_path_for(&path);
        SndFileReader { path, lock_path }
    }

    pub fn path(&self) -> &Path { &self.path }

    /// Read and deserialize the file, holding the shared lock only for the
    /// duration of the read.
    ///
    /// If `block` is `true`, waits for a writer holding the exclusive lock
    /// to finish. If `false`, fails immediately with `FileReadError::Locked`
    /// if the shared lock isn't immediately available.
    ///
    /// A missing file reads as `SndContents::default()` here (unlike
    /// `read_bytes`, which has no equivalent "default bytes" to fall back
    /// to and just reports `NotFound`).
    pub fn read(&self, block: bool) -> Result<SndContents, SndFileReadError> {
        match self.read_bytes(block) {
            Ok(bytes) => bincode_next::serde::decode_from_slice(&bytes, crate::SND_FORMAT)
                .map(|(contents, _)| contents)
                .map_err(SndFileReadError::Decode),
            Err(SndFileReadError::Io(err)) if err.kind() == std::io::ErrorKind::NotFound => {
                Ok(SndContents::default())
            },
            Err(err) => Err(err),
        }
    }

    /// Read the file's raw bytes, holding the shared lock only for the
    /// duration of the read — the same locking contract as
    /// [`read`](FileReader::read), without the bincode decode step. This is
    /// the primitive other readers (e.g. a Bevy `AssetReader`) that need
    /// locked access to the raw bytes, rather than an already-decoded
    /// `SndContents`, should use.
    pub fn read_bytes(&self, block: bool) -> Result<Vec<u8>, SndFileReadError> {
        fs::create_dir_all(self.parent_dir())?;

        let lock_file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&self.lock_path)?;

        if block {
            // Fully-qualified: see the matching note in `FileWriter::write` —
            // newer toolchains have their own stable `File::lock_shared` with
            // the same name, which as an inherent method would otherwise
            // shadow `fs4`'s trait method.
            FileExt::lock_shared(&lock_file)?;
        } else {
            FileExt::try_lock_shared(&lock_file).map_err(|err| match err {
                fs4::TryLockError::WouldBlock => SndFileReadError::Locked,
                fs4::TryLockError::Error(err) => SndFileReadError::Io(err),
            })?;
        }

        // Read while the shared lock is held, then release it immediately:
        // the caller gets owned bytes back and is free to sit on them for as
        // long as it wants without holding up a writer that comes along
        // afterward.
        let result = fs::read(&self.path).map_err(SndFileReadError::from);
        let _ = FileExt::unlock(&lock_file);
        result
    }

    pub(crate) fn parent_dir(&self) -> &Path {
        self.path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    }
}
