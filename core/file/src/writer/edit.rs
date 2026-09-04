use smol_str::SmolStr;

use crate::{
    RawValue, RecordId, SndConnection, SndNodeData,
    graph::{GraphEditOperations, GraphId},
    listmap::{ListMapEditOperations, ListMapId},
    properties::PropertiesEditOperations,
};

/// A single CRDT edit batch targeting one sub-database within a
/// [`SndContents`] file, paired with the checksum the caller last observed
/// for that sub-database (see the `revise`/`apply` methods on the
/// individual databases for what "checksum" means here).
///
/// If the target graph/map id hasn't been written before, it's created on
/// first use — there's no separate "create" step.
pub enum SndFileEdit {
    Graph {
        graph:      GraphId,
        checksum:   u64,
        operations: GraphEditOperations<SndNodeData, SndConnection>,
    },
    Properties {
        checksum:   u64,
        operations: PropertiesEditOperations<SmolStr, RawValue>,
    },
    Profiles {
        map:        ListMapId,
        checksum:   u64,
        operations: ListMapEditOperations<RecordId, SmolStr, RawValue>,
    },
    Themes {
        map:        ListMapId,
        checksum:   u64,
        operations: ListMapEditOperations<SmolStr, SmolStr, RawValue>,
    },
    Executions {
        map:        ListMapId,
        checksum:   u64,
        operations: ListMapEditOperations<RecordId, SmolStr, RawValue>,
    },
}
