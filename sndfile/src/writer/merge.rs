use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
};

use fs4::FileExt;
use smol_str::SmolStr;

use crate::{
    RecordId, SndConnection, SndContents, SndData, SndFileWriteError, SndNodeData,
    graph::{GraphError, GraphId},
    listmap::{ListMapError, ListMapId},
    properties::{PropertiesEditOperations, PropertiesError},
    writer::SndFileWriter,
};

/// The cached per-store checksum of every sub-database in a [`SndContents`],
/// snapshotted at the point a caller last synced with disk (load, or the
/// last successful [`save`](SndFileWriter::save)). [`save`] uses one of
/// these to scope conflict detection independently per store, rather than
/// [`SndContents::checksum`]'s single whole-file hash, which can't tell you
/// *which* store diverged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SndStoreChecksums {
    pub graph:        u64,
    pub properties:   u64,
    pub linked_files: u64,
    pub profiles:     u64,
    pub themes:       u64,
    pub executions:   u64,
}

impl SndStoreChecksums {
    /// The current per-store checksums of `contents`, suitable as a fresh
    /// sync baseline right after a load or a successful save.
    pub fn of(contents: &SndContents) -> Self {
        SndStoreChecksums {
            graph:        contents.graph.checksum(),
            properties:   contents.properties.checksum(),
            linked_files: contents.linked_files.checksum(),
            profiles:     contents.profiles.checksum(),
            themes:       contents.themes.checksum(),
            executions:   contents.executions.checksum(),
        }
    }
}

/// Every conflict [`save`](SndFileWriter::save) ran into while trying to
/// replay a caller's local changes onto the current on-disk state, grouped
/// by store and (where a store has more than one CRDT instance, i.e.
/// `graph`/`profiles`/`themes`/`executions`) by which instance.
///
/// Each entry is the raw `*Error` list a sub-database's own `revise`/`apply`
/// returned -- not narrowed to just the `Conflict` variant -- since a replay
/// can also fail for structural reasons (e.g. `InvalidNodeId`, if the other
/// writer deleted a node the local changes still reference). A caller
/// building a conflict-resolution UI should treat `Conflict(..)` entries as
/// resolvable pick-a-side choices and anything else as a harder failure to
/// surface directly.
#[derive(Debug, Default)]
pub struct SndSaveConflicts {
    pub graph:        BTreeMap<GraphId, Vec<GraphError<SndNodeData, SndConnection>>>,
    pub properties:   Vec<PropertiesError<SmolStr, SndData>>,
    pub linked_files: Vec<PropertiesError<usize, std::path::PathBuf>>,
    pub profiles:     BTreeMap<ListMapId, Vec<ListMapError<RecordId, SmolStr, SndData>>>,
    pub themes:       BTreeMap<ListMapId, Vec<ListMapError<SmolStr, SmolStr, SndData>>>,
    pub executions:   BTreeMap<ListMapId, Vec<ListMapError<RecordId, SmolStr, SndData>>>,
}

impl SndSaveConflicts {
    fn is_empty(&self) -> bool {
        self.graph.is_empty()
            && self.properties.is_empty()
            && self.linked_files.is_empty()
            && self.profiles.is_empty()
            && self.themes.is_empty()
            && self.executions.is_empty()
    }
}

/// A caller's choice for one previously-conflicting store instance: keep the
/// local side (discard whatever the external writer did to it since
/// `baseline`) or keep the remote/on-disk side (discard the local changes
/// instead).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    KeepMine,
    KeepTheirs,
}

/// Per-instance resolutions chosen for a previous [`SndSaveConflicts`], fed
/// back into [`save`](SndFileWriter::save) to commit them. An id with no
/// entry here is replayed the normal way (scoped to `baseline`, which can
/// still surface a *new* conflict if a third writer touched it in the
/// meantime); an id with an entry either forces the local side on
/// (`KeepMine`) or is left untouched (`KeepTheirs`, since the fresh
/// on-disk read already *is* the remote side).
#[derive(Debug, Default)]
pub struct SndConflictResolutions {
    pub graph:        BTreeMap<GraphId, ConflictResolution>,
    pub properties:   Option<ConflictResolution>,
    pub linked_files: Option<ConflictResolution>,
    pub profiles:     BTreeMap<ListMapId, ConflictResolution>,
    pub themes:       BTreeMap<ListMapId, ConflictResolution>,
    pub executions:   BTreeMap<ListMapId, ConflictResolution>,
}

/// Outcome of [`save`](SndFileWriter::save): either the merged contents were
/// written to disk, or one or more stores conflicted and nothing was
/// touched.
///
/// `Saved` carries the full merged [`SndContents`], not just its checksums:
/// replaying local changes onto the fresh on-disk copy mints new revision
/// ids/timestamps even when nothing external changed (a "clean" save still
/// collapses whatever local revisions accumulated since baseline into one
/// new revision on the copy that gets written). So what's now on disk is
/// never byte-identical to the caller's `local`, even without a real
/// conflict -- the caller must replace its in-memory copy with this, not
/// just bump its baseline checksums, or the next save's diffing will be
/// comparing against a `local` that never actually matched anything on
/// disk.
#[derive(Debug)]
pub enum SndSaveResult {
    Saved(SndContents),
    Conflicts(SndSaveConflicts),
}

impl SndFileWriter {
    /// Save `local` to disk, replaying every local change made since
    /// `baseline` onto whatever is *currently* on disk, so a concurrent
    /// external writer's changes are preserved rather than clobbered.
    ///
    /// Unlike [`write`](SndFileWriter::write) (one store, one edit,
    /// bring-your-own checksum) this spans all six sub-databases and holds
    /// the file lock for the whole read-merge-write cycle, so a second
    /// writer can't land a change in the middle of the merge.
    ///
    /// `graph`/`profiles`/`themes`/`executions` have their own revision
    /// logs, so local changes are recovered directly from `local` via
    /// `revisions_since`. `properties`/`linked_files` are revision-free, so
    /// the caller must supply what it changed since `baseline` itself
    /// (`local_properties_ops`/`local_linked_files_ops`) -- there's nothing
    /// in the store to reconstruct that from after the fact.
    ///
    /// Returns [`SndSaveResult::Conflicts`] without writing anything if any
    /// store's replay conflicts; the caller resolves (see
    /// [`ConflictResolution`]) and calls `save` again -- typically with a
    /// freshly-baselined `local` and `resolutions` filled in for whichever
    /// ids the user picked a side for. An id in `resolutions` skips the
    /// normal baseline-scoped replay: `KeepMine` force-applies the local
    /// side (using the fresh read's own checksum as the call's baseline, so
    /// it can never conflict again), `KeepTheirs` is left untouched (the
    /// fresh on-disk read already *is* the remote side). Pass
    /// `&SndConflictResolutions::default()` for a first attempt.
    pub fn save(
        &self,
        local: &SndContents,
        baseline: &SndStoreChecksums,
        local_properties_ops: PropertiesEditOperations<SmolStr, SndData>,
        local_linked_files_ops: PropertiesEditOperations<usize, std::path::PathBuf>,
        resolutions: &SndConflictResolutions,
        block: bool,
    ) -> Result<SndSaveResult, SndFileWriteError> {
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

        let result = self.save_locked(
            local,
            baseline,
            local_properties_ops,
            local_linked_files_ops,
            resolutions,
        );
        let _ = FileExt::unlock(&lock_file);
        result
    }

    fn save_locked(
        &self,
        local: &SndContents,
        baseline: &SndStoreChecksums,
        local_properties_ops: PropertiesEditOperations<SmolStr, SndData>,
        local_linked_files_ops: PropertiesEditOperations<usize, std::path::PathBuf>,
        resolutions: &SndConflictResolutions,
    ) -> Result<SndSaveResult, SndFileWriteError> {
        let mut fresh = self.read_contents()?;
        let mut conflicts = SndSaveConflicts::default();

        for graph_id in local.graph.graph_ids() {
            let Ok(ops) = local.graph.revisions_since(graph_id, baseline.graph) else {
                continue;
            };
            if ops.is_empty() {
                continue;
            }
            fresh.graph.entry(graph_id).or_insert_with(Vec::new);
            match resolutions.graph.get(&graph_id) {
                Some(ConflictResolution::KeepTheirs) => continue,
                Some(ConflictResolution::KeepMine) => {
                    let live = fresh.graph.checksum();
                    if let Err(errors) = fresh.graph.revise(graph_id, live, ops) {
                        conflicts.graph.insert(graph_id, errors);
                    }
                },
                None => {
                    if let Err(errors) = fresh.graph.revise(graph_id, baseline.graph, ops) {
                        conflicts.graph.insert(graph_id, errors);
                    }
                },
            }
        }

        if !local_properties_ops.is_empty() {
            match resolutions.properties {
                Some(ConflictResolution::KeepTheirs) => {},
                Some(ConflictResolution::KeepMine) => {
                    let live = fresh.properties.checksum();
                    if let Err(errors) = fresh.properties.apply(live, local_properties_ops) {
                        conflicts.properties = errors;
                    }
                },
                None => {
                    if let Err(errors) = fresh
                        .properties
                        .apply(baseline.properties, local_properties_ops)
                    {
                        conflicts.properties = errors;
                    }
                },
            }
        }

        if !local_linked_files_ops.is_empty() {
            match resolutions.linked_files {
                Some(ConflictResolution::KeepTheirs) => {},
                Some(ConflictResolution::KeepMine) => {
                    let live = fresh.linked_files.checksum();
                    if let Err(errors) = fresh.linked_files.apply(live, local_linked_files_ops) {
                        conflicts.linked_files = errors;
                    }
                },
                None => {
                    if let Err(errors) = fresh
                        .linked_files
                        .apply(baseline.linked_files, local_linked_files_ops)
                    {
                        conflicts.linked_files = errors;
                    }
                },
            }
        }

        for map_id in local.profiles.map_ids() {
            let Ok(ops) = local.profiles.revisions_since(map_id, baseline.profiles) else {
                continue;
            };
            if ops.is_empty() {
                continue;
            }
            #[allow(clippy::map_entry)]
            if !fresh.profiles.contains_key(&map_id) {
                fresh.profiles.insert(map_id, Vec::new());
            }
            match resolutions.profiles.get(&map_id) {
                Some(ConflictResolution::KeepTheirs) => continue,
                Some(ConflictResolution::KeepMine) => {
                    let live = fresh.profiles.checksum();
                    if let Err(errors) = fresh.profiles.revise(map_id, live, ops) {
                        conflicts.profiles.insert(map_id, errors);
                    }
                },
                None => {
                    if let Err(errors) = fresh.profiles.revise(map_id, baseline.profiles, ops) {
                        conflicts.profiles.insert(map_id, errors);
                    }
                },
            }
        }

        for map_id in local.themes.map_ids() {
            let Ok(ops) = local.themes.revisions_since(map_id, baseline.themes) else {
                continue;
            };
            if ops.is_empty() {
                continue;
            }
            #[allow(clippy::map_entry)]
            if !fresh.themes.contains_key(&map_id) {
                fresh.themes.insert(map_id, Vec::new());
            }
            match resolutions.themes.get(&map_id) {
                Some(ConflictResolution::KeepTheirs) => continue,
                Some(ConflictResolution::KeepMine) => {
                    let live = fresh.themes.checksum();
                    if let Err(errors) = fresh.themes.revise(map_id, live, ops) {
                        conflicts.themes.insert(map_id, errors);
                    }
                },
                None => {
                    if let Err(errors) = fresh.themes.revise(map_id, baseline.themes, ops) {
                        conflicts.themes.insert(map_id, errors);
                    }
                },
            }
        }

        for map_id in local.executions.map_ids() {
            let Ok(ops) = local
                .executions
                .revisions_since(map_id, baseline.executions)
            else {
                continue;
            };
            if ops.is_empty() {
                continue;
            }
            #[allow(clippy::map_entry)]
            if !fresh.executions.contains_key(&map_id) {
                fresh.executions.insert(map_id, Vec::new());
            }
            match resolutions.executions.get(&map_id) {
                Some(ConflictResolution::KeepTheirs) => continue,
                Some(ConflictResolution::KeepMine) => {
                    let live = fresh.executions.checksum();
                    if let Err(errors) = fresh.executions.revise(map_id, live, ops) {
                        conflicts.executions.insert(map_id, errors);
                    }
                },
                None => {
                    if let Err(errors) = fresh.executions.revise(map_id, baseline.executions, ops) {
                        conflicts.executions.insert(map_id, errors);
                    }
                },
            }
        }

        if !conflicts.is_empty() {
            return Ok(SndSaveResult::Conflicts(conflicts));
        }

        self.write_contents(&fresh)?;
        Ok(SndSaveResult::Saved(fresh))
    }
}
