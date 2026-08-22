pub mod graph;
pub mod listmap;
pub mod properties;
pub mod writer;

mod data;
mod reader;

pub mod asset;

use std::{
    collections::BTreeMap,
    hash::BuildHasher,
    path::{Path, PathBuf},
};

use bevy::platform::hash::FixedState;
pub use data::{SndConnection, SndConnectionQuality, SndData};
pub use reader::{SndFileReadError, SndFileReader};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
pub use writer::{
    ConflictResolution, SndConflictResolutions, SndFileEdit, SndFileWriteError, SndFileWriter,
    SndSaveConflicts, SndSaveResult, SndStoreChecksums,
};

/// The `<file>.lock` sidecar path for a given data file path. Shared by
/// [`FileWriter`] and [`FileReader`] so they always agree on which lock
/// coordinates access to a given file — computing this independently in two
/// places would silently break that coordination if the two ever drifted.
pub(crate) fn lock_path_for(path: &Path) -> PathBuf {
    let mut lock_path = path.as_os_str().to_os_string();
    lock_path.push(".lock");
    PathBuf::from(lock_path)
}

/// The id of a profile or execution record — just a `Uuid`, kept as its own
/// alias rather than reusing `node::GraphNodeId` so the type doesn't imply
/// these records are graph nodes (they aren't).
pub type RecordId = uuid::Uuid;
pub type GraphNodeId = uuid::Uuid;

#[derive(Debug, Default, Hash, Serialize, Deserialize)]
#[derive(bevy::asset::Asset, bevy::reflect::TypePath)]
pub struct SndContents {
    pub graph:        graph::GraphDatabase<BTreeMap<SmolStr, SndData>, SndConnection>,
    pub properties:   properties::PropertiesDatabase,
    pub linked_files: properties::PropertiesDatabase<usize, std::path::PathBuf>,
    pub profiles:     listmap::ListMapDatabase<RecordId, SmolStr, SndData>,
    pub themes:       listmap::ListMapDatabase<SmolStr, SmolStr, SndData>,
    pub executions:   listmap::ListMapDatabase<RecordId, SmolStr, SndData>,
}

impl SndContents {
    pub fn checksum(&self) -> u64 { FixedState::default().hash_one(self) }
}
