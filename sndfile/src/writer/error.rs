use std::collections::BTreeMap;

use smol_str::SmolStr;

use crate::{
    RecordId, SndConnection, SndData, graph::GraphError, listmap::ListMapError,
    properties::PropertiesError,
};

/// Errors that can occur while writing a [`FileEdit`] to disk.
///
/// The `Graph`/`Properties`/`Profiles`/`Themes`/`Executions` variants
/// carry conflicts from the corresponding sub-database's own conflict
/// detection: when one of these is returned, nothing was written to disk,
/// and the caller can inspect the conflicts, resolve them, and resubmit.
#[derive(Debug)]
pub enum SndFileWriteError {
    /// Another writer currently holds the file lock and `write` was called
    /// with `block: false`.
    Locked,
    Io(std::io::Error),
    Encode(bincode::Error),
    Decode(bincode::Error),
    Graph(Vec<GraphError<BTreeMap<SmolStr, SndData>, SndConnection>>),
    Properties(Vec<PropertiesError<SmolStr, SndData>>),
    Profiles(Vec<ListMapError<RecordId, SmolStr, SndData>>),
    Themes(Vec<ListMapError<SmolStr, SmolStr, SndData>>),
    Executions(Vec<ListMapError<RecordId, SmolStr, SndData>>),
}

impl From<std::io::Error> for SndFileWriteError {
    fn from(err: std::io::Error) -> Self { SndFileWriteError::Io(err) }
}
