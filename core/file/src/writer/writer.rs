use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
};

use fs4::FileExt;

use crate::{SndContents, SndFileEdit, SndFileWriteError};

/// Writes [`FileEdit`]s to a [`SndContents`] file at a fixed path.
///
/// Every [`write`](FileWriter::write) call performs a full
/// lock-read-modify-write cycle: it takes an OS-level exclusive lock on a
/// `<file>.lock` sidecar (via `fs4`, so this holds across processes, not
/// just threads), reads and deserializes whatever is currently on disk (or
/// starts from an empty file), applies the edit through the target
/// sub-database's own CRDT `revise`/`apply`, and — only if that succeeds —
/// serializes the result and atomically replaces the target file (write to
/// a temp file in the same directory, then rename over the target) before
/// releasing the lock. A conflict is returned without touching disk at all.
///
/// The sidecar lock file, rather than the data file itself, is what's
/// locked: locking the data file directly wouldn't survive the atomic
/// rename, since a lock is tied to the specific file description that's
/// replaced on rename, not to the path.
#[derive(Debug, Clone)]
pub struct SndFileWriter {
    pub(crate) path:      PathBuf,
    pub(crate) lock_path: PathBuf,
}

impl SndFileWriter {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let lock_path = crate::lock_path_for(&path);
        SndFileWriter { path, lock_path }
    }

    pub fn path(&self) -> &Path { &self.path }

    /// Apply `edit` to the file, returning the edited sub-database's new
    /// checksum on success.
    ///
    /// If `block` is `true`, waits for any other writer holding the lock to
    /// finish. If `false`, fails immediately with `FileWriteError::Locked`
    /// if the lock isn't immediately available, leaving retry timing up to
    /// the caller.
    pub fn write(&self, edit: SndFileEdit, block: bool) -> Result<u64, SndFileWriteError> {
        let dir = self.parent_dir();
        fs::create_dir_all(dir)?;

        let lock_file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&self.lock_path)?;

        if block {
            // Fully-qualified: newer toolchains have their own stable
            // `File::lock`/`try_lock` with matching names, which as
            // inherent methods would otherwise shadow `fs4`'s trait
            // methods. `fs4` is used explicitly rather than relying on
            // that, since it's what supports older toolchains too.
            FileExt::lock(&lock_file)?;
        } else {
            FileExt::try_lock(&lock_file).map_err(|err| match err {
                fs4::TryLockError::WouldBlock => SndFileWriteError::Locked,
                fs4::TryLockError::Error(err) => SndFileWriteError::Io(err),
            })?;
        }

        let result = self.write_locked(edit);
        let _ = FileExt::unlock(&lock_file);
        result
    }

    /// Persist a complete materialized snapshot through the op log. This is
    /// intended for callers such as Bevy's asset saver that already own a
    /// complete `SndContents`, rather than raw serialized bytes.
    pub fn write_contents(
        &self,
        contents: &SndContents,
        block: bool,
    ) -> Result<(), SndFileWriteError> {
        let dir = self.parent_dir();
        fs::create_dir_all(dir)?;

        let lock_file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&self.lock_path)?;

        if block {
            FileExt::lock(&lock_file)?;
        } else {
            FileExt::try_lock(&lock_file).map_err(|err| match err {
                fs4::TryLockError::WouldBlock => SndFileWriteError::Locked,
                fs4::TryLockError::Error(err) => SndFileWriteError::Io(err),
            })?;
        }

        let result = self.replace_contents_locked(contents);
        let _ = FileExt::unlock(&lock_file);
        result
    }

    fn write_locked(&self, edit: SndFileEdit) -> Result<u64, SndFileWriteError> {
        let mut contents = self.read_contents()?;

        let checksum = match edit {
            SndFileEdit::Graph {
                graph,
                checksum,
                operations,
            } => {
                contents.graph.entry(graph).or_insert_with(Vec::new);
                contents
                    .graph
                    .revise(graph, checksum, operations)
                    .map_err(SndFileWriteError::Graph)?;
                contents.graph.checksum()
            },
            SndFileEdit::Properties {
                checksum,
                operations,
            } => {
                contents
                    .properties
                    .apply(checksum, operations)
                    .map_err(SndFileWriteError::Properties)?;
                contents.properties.checksum()
            },
            SndFileEdit::Profiles {
                map,
                checksum,
                operations,
            } => {
                // Not `.entry()`: `ListMapDatabase` has its own inherent
                // `entry(&self, map, key)` (a value lookup) that shadows the
                // `Deref`-based `BTreeMap::entry` this would otherwise reach.
                #[allow(clippy::map_entry)]
                if !contents.profiles.contains_key(&map) {
                    contents.profiles.insert(map, Vec::new());
                }
                contents
                    .profiles
                    .revise(map, checksum, operations)
                    .map_err(SndFileWriteError::Profiles)?;
                contents.profiles.checksum()
            },
            SndFileEdit::Themes {
                map,
                checksum,
                operations,
            } => {
                #[allow(clippy::map_entry)]
                if !contents.themes.contains_key(&map) {
                    contents.themes.insert(map, Vec::new());
                }
                contents
                    .themes
                    .revise(map, checksum, operations)
                    .map_err(SndFileWriteError::Themes)?;
                contents.themes.checksum()
            },
            SndFileEdit::Executions {
                map,
                checksum,
                operations,
            } => {
                #[allow(clippy::map_entry)]
                if !contents.executions.contains_key(&map) {
                    contents.executions.insert(map, Vec::new());
                }
                contents
                    .executions
                    .revise(map, checksum, operations)
                    .map_err(SndFileWriteError::Executions)?;
                contents.executions.checksum()
            },
        };

        self.write_contents_locked(&contents)?;
        Ok(checksum)
    }

    pub(crate) fn read_contents(&self) -> Result<SndContents, SndFileWriteError> {
        crate::oplog::read_snd_contents(&self.path).map_err(SndFileWriteError::OpLog)
    }

    pub(crate) fn write_contents_locked(
        &self,
        contents: &SndContents,
    ) -> Result<(), SndFileWriteError> {
        let author = crate::oplog::registered_client_id(&self.path)
            .map_err(SndFileWriteError::OpLog)?
            .unwrap_or_default();
        crate::oplog::write_snd_contents_locked(&self.path, contents, author)
            .map_err(SndFileWriteError::OpLog)
    }

    fn replace_contents_locked(&self, contents: &SndContents) -> Result<(), SndFileWriteError> {
        let author = crate::oplog::registered_client_id(&self.path)
            .map_err(SndFileWriteError::OpLog)?
            .unwrap_or_default();
        crate::oplog::replace_snd_contents_locked(&self.path, contents, author)
            .map_err(SndFileWriteError::OpLog)
    }

    pub(crate) fn parent_dir(&self) -> &Path {
        self.path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    }
}
