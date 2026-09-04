use bevy::prelude::*;
use snd_app::core::{PendingVariablesOps, SessionClientId, WorkspaceHandle, WorkspacePath};
use snd_file::{
    SndContents,
    graph::GraphEditOperations,
    listmap::ListMapEditOperations,
    oplog::{AnyOp, TargetId, compute_selective_restore_ops},
    properties::PropertiesEditOperations,
};

/// Applies a persisted checkpoint as a new compensating edit to the working asset.
pub struct RestoreRevision {
    pub target:     TargetId,
    pub marker_seq: u64,
}

impl Command for RestoreRevision {
    type Out = ();

    fn apply(self, world: &mut World) {
        let Some(path) = world
            .get_resource::<WorkspacePath>()
            .map(|path| path.0.clone())
        else {
            return;
        };
        let author = world.resource::<SessionClientId>().0;
        let operations =
            match compute_selective_restore_ops(&path, &self.target, self.marker_seq, author) {
                Ok(Some(operations)) => operations,
                Ok(None) => {
                    warn!("revision is no longer available for restore");
                    return;
                },
                Err(error) => {
                    warn!("failed to compute revision restore: {error}");
                    return;
                },
            };
        if operations.is_empty() {
            return;
        }

        let handle = world.resource::<WorkspaceHandle>().0.clone();
        let mut variable_compensation = None;
        {
            let mut assets = world.resource_mut::<Assets<SndContents>>();
            let Some(mut contents) = assets.get_mut(&handle) else {
                return;
            };
            match self.target {
                TargetId::Graph(id) => {
                    let mut ops = GraphEditOperations::new();
                    ops.extend(operations.into_iter().filter_map(|op| match op {
                        AnyOp::Graph(op) => Some(op),
                        _ => None,
                    }));
                    let checksum = contents.graph.checksum();
                    if let Err(errors) = contents.graph.revise(id, checksum, ops) {
                        warn!("graph restore failed: {errors:?}");
                    }
                },
                TargetId::Theme(id) => {
                    let mut ops = ListMapEditOperations::new();
                    ops.extend(operations.into_iter().filter_map(|op| match op {
                        AnyOp::Theme(op) => Some(op),
                        _ => None,
                    }));
                    let checksum = contents.themes.checksum();
                    if let Err(errors) = contents.themes.revise(id, checksum, ops) {
                        warn!("theme restore failed: {errors:?}");
                    }
                },
                TargetId::Profile(id) => {
                    let mut ops = ListMapEditOperations::new();
                    ops.extend(operations.into_iter().filter_map(|op| match op {
                        AnyOp::Profile(op) => Some(op),
                        _ => None,
                    }));
                    let checksum = contents.profiles.checksum();
                    if let Err(errors) = contents.profiles.revise(id, checksum, ops) {
                        warn!("profile restore failed: {errors:?}");
                    }
                },
                TargetId::Variables => {
                    let mut ops = PropertiesEditOperations::new();
                    ops.extend(operations.into_iter().filter_map(|op| match op {
                        AnyOp::Properties(op) => Some(op),
                        _ => None,
                    }));
                    let checksum = contents.variables.checksum();
                    if let Err(errors) = contents.variables.apply(checksum, ops.clone()) {
                        warn!("variables restore failed: {errors:?}");
                    } else {
                        variable_compensation = Some(ops);
                    }
                },
                _ => warn!("target does not expose revision restore in the editor"),
            }
        }
        if let Some(mut compensation) = variable_compensation {
            let mut pending = world.resource_mut::<PendingVariablesOps>();
            let prior = std::mem::replace(&mut pending.0, PropertiesEditOperations::new());
            if let Err(error) = prior.merge_into_self(&mut compensation) {
                warn!("failed to record variable restore for save: {error:?}");
            }
            pending.0 = compensation;
        }
    }
}
