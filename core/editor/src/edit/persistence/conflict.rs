use snd_file::{SndSaveConflicts, graph::GraphId, listmap::ListMapId};

/// Identifies one conflicting store instance from a [`SndSaveConflicts`] -- a graph/map id for
/// the four revision-log stores, or a bare variant for the two singular, revision-free stores.
/// Carried on a conflict panel row's resolution buttons (wrapped in
/// `widgets::conflict_panel::ConflictRowTarget`, since bsn!'s component-attachment syntax wants a
/// tuple-struct constructor, not a bare pre-built enum value) so clicking one can tell
/// `ResolveSaveConflict` which entry in
/// [`PendingConflictSession::resolutions`](crate::core::PendingConflictSession) to fill in.
#[derive(Clone, Default, Copy, Debug, PartialEq, Eq)]
pub enum ConflictTarget {
    Graph(GraphId),
    #[default]
    Properties,
    LinkedFiles,
    Variables,
    Profiles(ListMapId),
    Themes(ListMapId),
    Executions(ListMapId),
}

/// One conflicting store instance, flattened out of a [`SndSaveConflicts`] for the conflicts
/// panel to render generically -- a target to resolve, plus a human-readable dump of what
/// diverged. `description` is built from the sub-database's own `Debug` output rather than a
/// bespoke per-conflict-variant renderer: every `*Conflict` variant already carries both sides'
/// values in its fields (see `snd_file::graph::GraphConflict`'s doc comment), so `{:?}` surfaces
/// the actual diff, just not prettified.
pub struct ConflictRow {
    pub target:      ConflictTarget,
    pub description: String,
}

/// Flattens every entry in `conflicts` into one row per conflicting store instance.
pub fn flatten_conflicts(conflicts: &SndSaveConflicts) -> Vec<ConflictRow> {
    let mut rows = Vec::new();

    for (id, errors) in &conflicts.graph {
        rows.push(ConflictRow {
            target:      ConflictTarget::Graph(*id),
            description: format!("{errors:#?}"),
        });
    }
    if !conflicts.properties.is_empty() {
        rows.push(ConflictRow {
            target:      ConflictTarget::Properties,
            description: format!("{:#?}", conflicts.properties),
        });
    }
    if !conflicts.linked_files.is_empty() {
        rows.push(ConflictRow {
            target:      ConflictTarget::LinkedFiles,
            description: format!("{:#?}", conflicts.linked_files),
        });
    }
    if !conflicts.variables.is_empty() {
        rows.push(ConflictRow {
            target:      ConflictTarget::Variables,
            description: format!("{:#?}", conflicts.variables),
        });
    }
    for (id, errors) in &conflicts.profiles {
        rows.push(ConflictRow {
            target:      ConflictTarget::Profiles(*id),
            description: format!("{errors:#?}"),
        });
    }
    for (id, errors) in &conflicts.themes {
        rows.push(ConflictRow {
            target:      ConflictTarget::Themes(*id),
            description: format!("{errors:#?}"),
        });
    }
    for (id, errors) in &conflicts.executions {
        rows.push(ConflictRow {
            target:      ConflictTarget::Executions(*id),
            description: format!("{errors:#?}"),
        });
    }

    rows
}
