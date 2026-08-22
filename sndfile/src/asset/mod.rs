use std::{
    marker::PhantomData,
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy::{
    app::prelude::*,
    asset::{
        AssetApp,
        io::{AssetReaderError, AssetSource, AssetSourceBuilder, AssetSourceId, VecReader},
    },
};

use crate::{
    SndContents, SndFileReadError, SndFileReader, SndFileWriteError, SndFileWriter,
    graph::GraphLink,
};

/// The default directory (relative to [`FileAssetReader::get_base_path`])
/// assets are loaded from when [`SndAssetSourcePlugin`] is built via
/// `Default`/[`SndAssetSourcePlugin::default`] rather than
/// [`SndAssetSourcePlugin::new`]. A caller that wants assets to live at an
/// absolute, caller-chosen directory instead — e.g. so `get_base_path`'s own
/// quirks (`CARGO_MANIFEST_DIR` under `cargo run`, the executable's
/// directory otherwise) never come into it — should use `new` with an
/// absolute path: `PathBuf::join` discards the base entirely when the
/// joined path is itself absolute, so this same plumbing works for both.
const ASSET_ROOT: &str = "assets";

/// The extension `FileReader`-backed CRDT files are recognized by. Only
/// paths with this extension get the locking treatment in
/// [`SndReader::read`]; everything else (textures, meshes, ...) falls
/// through to the wrapped default reader unchanged.
const EXTENSION: &str = "snd";

mod error;
mod loader;
mod reader;
mod saver;

#[cfg(test)]
mod tests;

pub use error::SndAssetLoaderError;
pub use loader::SndAssetLoader;
pub use reader::SndReader;
pub use saver::SndAssetSaver;

/// Registers the `.snd`-aware default asset source (the lock-coordinated
/// [`SndReader`]).
///
/// `register_asset_source` only takes effect if it runs *before* Bevy's
/// `AssetPlugin` builds — `AssetPlugin::build` fills in the default source
/// with a plain reader via `get_or_insert_with`, so it silently keeps
/// whatever was registered first, and Bevy logs an error if `AssetServer`
/// (inserted by `AssetPlugin`) already exists by the time this runs. So this
/// plugin must be added before `DefaultPlugins`, unlike
/// [`SndAssetLoaderPlugin`], which must come after it.
pub struct SndAssetSourcePlugin<T> {
    /// Where assets are read from, passed to `AssetSource::get_default_reader` verbatim -- see
    /// that function's own path-joining behavior for why an absolute path here means "exactly
    /// this directory, ignore `get_base_path`" rather than "relative to it".
    root:     PathBuf,
    _phantom: PhantomData<T>,
}

impl<T> Default for SndAssetSourcePlugin<T> {
    fn default() -> Self {
        Self {
            root:     PathBuf::from(ASSET_ROOT),
            _phantom: PhantomData,
        }
    }
}

impl<T> SndAssetSourcePlugin<T> {
    /// Reads assets from `root` instead of the default `<get_base_path>/assets`. Pass an
    /// absolute path to make `root` the asset directory outright, regardless of where
    /// `get_base_path` resolves to (`CARGO_MANIFEST_DIR` under `cargo run`, the executable's own
    /// directory otherwise) -- e.g. a CLI app that wants its assets rooted at the directory the
    /// user actually launched it from, or at the parent of a file the user opened.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root:     root.into(),
            _phantom: PhantomData,
        }
    }
}

impl<T: GraphLink> Plugin for SndAssetSourcePlugin<T> {
    fn build(&self, app: &mut App) {
        let root = self.root.clone();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || {
                Box::new(SndReader::<T> {
                    // This is the default reader for the current platform
                    inner:    AssetSource::get_default_reader(
                        root.to_string_lossy().into_owned(),
                    )(),
                    root:     root.clone(),
                    _phantom: Default::default(),
                })
            }),
        );
    }
}

/// Registers the [`SndContents`] type and its [`SndAssetLoader`].
///
/// Unlike [`SndAssetSourcePlugin`], this must be added *after*
/// `DefaultPlugins` — `init_asset`/`init_asset_loader` both require the
/// `AssetServer` resource `AssetPlugin` inserts to already exist.
pub struct SndAssetLoaderPlugin;

impl Plugin for SndAssetLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<SndContents>();
        app.init_asset_loader::<SndAssetLoader>();
    }
}

/// Locks, reads, and releases the lock on a snd file at `full_path`,
/// wrapping the bytes for Bevy to consume. Split out from
/// `SndReader::read` so it can be exercised directly in tests without
/// needing a full `App`/asset-server/task-pool harness — it's plain
/// synchronous I/O under the hood, same as `FileReader::read_bytes` itself.
fn read_snd_bytes(full_path: PathBuf, request_path: &Path) -> Result<VecReader, AssetReaderError> {
    // `FileReader::read_bytes` takes the shared lock, reads, and releases it
    // before returning -- the same "lock only for the instant of the read"
    // contract as everywhere else this crate reads a snd file, just
    // surfaced through Bevy's asset pipeline instead of called directly.
    let bytes = SndFileReader::new(full_path)
        .read_bytes(true)
        .map_err(|err| to_asset_reader_error(err, request_path))?;
    Ok(VecReader::new(bytes))
}

/// Locks, atomically writes, and releases the lock on a snd file at
/// `full_path`, given the already-`bincode`-encoded bytes of a
/// [`SndContents`]. Split out from [`SndAssetSaver::save`] for the
/// same reason [`read_snd_bytes`] is split out from
/// `SndReader::read` — plain synchronous I/O that's easy to exercise
/// directly in tests without a full `App`/asset-server harness.
fn write_snd_bytes(full_path: PathBuf, bytes: &[u8]) -> Result<(), SndAssetLoaderError> {
    // `FileWriter::write_bytes` takes the exclusive lock, atomically
    // replaces the file, and releases the lock before returning -- the
    // save-side counterpart to `FileReader::read_bytes`'s "lock only for
    // the instant of the I/O" contract.
    SndFileWriter::new(full_path)
        .write_bytes(bytes, true)
        .map_err(to_asset_saver_error)
}

fn to_asset_saver_error(err: SndFileWriteError) -> SndAssetLoaderError {
    match err {
        SndFileWriteError::Io(io_err) => SndAssetLoaderError::Io(io_err),
        SndFileWriteError::Encode(err) => SndAssetLoaderError::Encode(err),
        SndFileWriteError::Decode(err) => SndAssetLoaderError::Decode(err),
        SndFileWriteError::Locked => {
            SndAssetLoaderError::Io(std::io::Error::other("snd file lock held"))
        },
        // `write_bytes` never touches the CRDT read-modify-write cycle that
        // produces these -- unreachable in practice, kept as a plain I/O
        // error, same as `to_asset_reader_error`'s catch-all, rather than
        // giving it its own dead code path.
        SndFileWriteError::Graph(_)
        | SndFileWriteError::Properties(_)
        | SndFileWriteError::Profiles(_)
        | SndFileWriteError::Themes(_)
        | SndFileWriteError::Executions(_) => SndAssetLoaderError::Io(std::io::Error::other(
            "unexpected CRDT conflict while writing snd asset bytes",
        )),
    }
}

fn to_asset_reader_error(err: SndFileReadError, path: &Path) -> AssetReaderError {
    match err {
        SndFileReadError::Io(io_err) if io_err.kind() == std::io::ErrorKind::NotFound => {
            AssetReaderError::NotFound(path.to_path_buf())
        },
        SndFileReadError::Io(io_err) => AssetReaderError::Io(Arc::new(io_err)),
        // `read_bytes` never decodes, and a held write lock is just an I/O
        // stall from the reader's point of view -- both map to a plain I/O
        // error rather than getting their own `AssetReaderError` variants.
        other => AssetReaderError::Io(Arc::new(std::io::Error::other(format!("{other:?}")))),
    }
}
