use smol_str::SmolStr;

use crate::{
    RawValue, RecordId, SndConnection, SndNodeData, graph::GraphError, listmap::ListMapError,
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
    OpLog(crate::oplog::OpLogError),
    Graph(Vec<GraphError<SndNodeData, SndConnection>>),
    Properties(Vec<PropertiesError<SmolStr, RawValue>>),
    Profiles(Vec<ListMapError<RecordId, SmolStr, RawValue>>),
    Themes(Vec<ListMapError<SmolStr, SmolStr, RawValue>>),
    Executions(Vec<ListMapError<RecordId, SmolStr, RawValue>>),
}

impl From<std::io::Error> for SndFileWriteError {
    fn from(err: std::io::Error) -> Self { SndFileWriteError::Io(err) }
}
