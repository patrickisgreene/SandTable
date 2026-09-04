use std::path::Path;

use chrono::{DateTime, Utc};
use smol_str::SmolStr;

use super::{AnyOp, ClientId, OpKind, OpLogError, OpRecord, TargetId, scan};
use crate::{
    RawValue, RecordId, SndConnection, SndNodeData,
    graph::{GraphEditOperations, GraphState},
    listmap::{ListMapEditOperations, ListMapState},
    properties::{PropertiesEditOperations, PropertiesState},
};

/// One persisted checkpoint and the fine-grained operations it closes.
#[derive(Debug, Clone)]
pub struct TargetRevisionHistory {
    pub seq:        u64,
    pub timestamp:  DateTime<Utc>,
    pub author:     ClientId,
    pub label:      String,
    pub operations: Vec<AnyOp>,
}

/// Reads a target's checkpoint history oldest-first. Cache snapshots are deliberately omitted.
pub fn revision_history(
    path: &Path,
    target: &TargetId,
) -> Result<Vec<TargetRevisionHistory>, OpLogError> {
    let (_, lines) = scan(path)?;
    let mut pending = Vec::new();
    let mut history = Vec::new();
    for line in lines
        .into_iter()
        .filter(|line| &line.record.target == target)
    {
        match line.record.kind {
            OpKind::Op(operation) => pending.push(operation),
            OpKind::RevisionMarker { label } => history.push(TargetRevisionHistory {
                seq: line.record.seq,
                timestamp: line.record.ts,
                author: line.record.author,
                label,
                operations: std::mem::take(&mut pending),
            }),
            OpKind::Snapshot(_) | OpKind::ClientRegistration(_) | OpKind::Index(_) => {},
        }
    }
    Ok(history)
}

/// Computes a forward compensation that removes only `author`'s operations after `marker_seq`.
/// Other authors' later operations remain in the replay and therefore in the desired state.
pub fn compute_selective_restore_ops(
    path: &Path,
    target: &TargetId,
    marker_seq: u64,
    author: ClientId,
) -> Result<Option<Vec<AnyOp>>, OpLogError> {
    let (_, lines) = scan(path)?;
    let records: Vec<_> = lines
        .into_iter()
        .map(|line| line.record)
        .filter(|record| &record.target == target)
        .collect();
    if !records.iter().any(|record| {
        record.seq == marker_seq && matches!(record.kind, OpKind::RevisionMarker { .. })
    }) {
        return Ok(None);
    }
    let current = materialize_target(target, &records, None)?;
    let desired = materialize_target(target, &records, Some((marker_seq, author)))?;
    Ok(compute_restore_ops(target, &current, &desired))
}

fn materialize_target(
    target: &TargetId,
    records: &[OpRecord],
    exclusion: Option<(u64, ClientId)>,
) -> Result<String, OpLogError> {
    let boundary = exclusion.map(|(seq, _)| seq).unwrap_or(u64::MAX);
    let baseline = records
        .iter()
        .rposition(|record| record.seq <= boundary && matches!(record.kind, OpKind::Snapshot(_)));
    let start = baseline.map_or(0, |index| index + 1);
    let snapshot = baseline.and_then(|index| match &records[index].kind {
        OpKind::Snapshot(ron) => Some(ron.as_str()),
        _ => None,
    });

    macro_rules! replay {
        ($state:ty, $operations:ty, $variant:ident) => {{
            let mut state: $state = snapshot
                .and_then(|ron| ron::de::from_str(ron).ok())
                .unwrap_or_default();
            for record in &records[start..] {
                if exclusion
                    .is_some_and(|(seq, author)| record.seq > seq && record.author == author)
                {
                    continue;
                }
                if let OpKind::Op(AnyOp::$variant(operation)) = &record.kind {
                    let mut operations = <$operations>::new();
                    operations.push(operation.clone());
                    let _ = state.apply(&operations);
                }
            }
            ron::ser::to_string(&state).map_err(|error| OpLogError::Corrupt {
                offset: 0,
                reason: format!("failed to materialize restore state: {error}"),
            })?
        }};
    }

    Ok(match target {
        TargetId::Graph(_) => {
            replay!(GraphState<SndNodeData, SndConnection>, GraphEditOperations<SndNodeData, SndConnection>, Graph)
        },
        TargetId::Theme(_) => {
            replay!(ListMapState<SmolStr, SmolStr, RawValue>, ListMapEditOperations<SmolStr, SmolStr, RawValue>, Theme)
        },
        TargetId::Profile(_) => {
            replay!(ListMapState<RecordId, SmolStr, RawValue>, ListMapEditOperations<RecordId, SmolStr, RawValue>, Profile)
        },
        TargetId::Execution(_) => {
            replay!(ListMapState<RecordId, SmolStr, RawValue>, ListMapEditOperations<RecordId, SmolStr, RawValue>, Execution)
        },
        TargetId::Properties | TargetId::Variables => {
            replay!(PropertiesState<SmolStr, RawValue>, PropertiesEditOperations<SmolStr, RawValue>, Properties)
        },
        TargetId::LinkedFiles => {
            replay!(PropertiesState<usize, std::path::PathBuf>, PropertiesEditOperations<usize, std::path::PathBuf>, LinkedFiles)
        },
        TargetId::AiAgent(_)
        | TargetId::AiProvider(_)
        | TargetId::AiConversation(_)
        | TargetId::AiPairing(_)
        | TargetId::AiAudit => snapshot.unwrap_or_default().to_owned(),
        TargetId::File => return Ok(String::new()),
    })
}

/// Computes the compensating `AnyOp` batch that restores `target` from its `current` materialized
/// state back to a `desired` (e.g. earlier) one -- `design/app/Revisions.md`'s compensating
/// restore, dispatched to the right domain-specific `*State::diff` based on `target`'s own
/// variant. Both states are each domain's own `Snapshot` payload shape (RON-encoded, the same
/// shape `oplog::snd_format`/an `OpKind::Snapshot` line already carries) -- this doesn't know or
/// care how they were obtained (today, always a single whole-state `Snapshot` line; once real
/// incremental per-op history lands, a fold up to a `RevisionMarker` works exactly the same way,
/// since `diff` only ever needs two materialized states, not the path between them).
///
/// `None` for `TargetId::File` (Meta bookkeeping, never a restore target) or if either RON string
/// fails to parse as that domain's state shape.
pub fn compute_restore_ops(
    target: &TargetId,
    current_ron: &str,
    desired_ron: &str,
) -> Option<Vec<AnyOp>> {
    match target {
        TargetId::Graph(_) => {
            let current: GraphState<SndNodeData, SndConnection> =
                ron::de::from_str(current_ron).ok()?;
            let desired: GraphState<SndNodeData, SndConnection> =
                ron::de::from_str(desired_ron).ok()?;
            Some(
                current
                    .diff(&desired)
                    .iter()
                    .cloned()
                    .map(AnyOp::Graph)
                    .collect(),
            )
        },
        TargetId::Theme(_) => {
            let current: ListMapState<SmolStr, SmolStr, RawValue> =
                ron::de::from_str(current_ron).ok()?;
            let desired: ListMapState<SmolStr, SmolStr, RawValue> =
                ron::de::from_str(desired_ron).ok()?;
            Some(
                current
                    .diff(&desired)
                    .iter()
                    .cloned()
                    .map(AnyOp::Theme)
                    .collect(),
            )
        },
        TargetId::Profile(_) => {
            let current: ListMapState<RecordId, SmolStr, RawValue> =
                ron::de::from_str(current_ron).ok()?;
            let desired: ListMapState<RecordId, SmolStr, RawValue> =
                ron::de::from_str(desired_ron).ok()?;
            Some(
                current
                    .diff(&desired)
                    .iter()
                    .cloned()
                    .map(AnyOp::Profile)
                    .collect(),
            )
        },
        TargetId::Execution(_) => {
            let current: ListMapState<RecordId, SmolStr, RawValue> =
                ron::de::from_str(current_ron).ok()?;
            let desired: ListMapState<RecordId, SmolStr, RawValue> =
                ron::de::from_str(desired_ron).ok()?;
            Some(
                current
                    .diff(&desired)
                    .iter()
                    .cloned()
                    .map(AnyOp::Execution)
                    .collect(),
            )
        },
        TargetId::Properties | TargetId::Variables => {
            let current: PropertiesState<SmolStr, RawValue> =
                ron::de::from_str(current_ron).ok()?;
            let desired: PropertiesState<SmolStr, RawValue> =
                ron::de::from_str(desired_ron).ok()?;
            Some(
                current
                    .diff(&desired)
                    .iter()
                    .cloned()
                    .map(AnyOp::Properties)
                    .collect(),
            )
        },
        TargetId::LinkedFiles => {
            let current: PropertiesState<usize, std::path::PathBuf> =
                ron::de::from_str(current_ron).ok()?;
            let desired: PropertiesState<usize, std::path::PathBuf> =
                ron::de::from_str(desired_ron).ok()?;
            Some(
                current
                    .diff(&desired)
                    .iter()
                    .cloned()
                    .map(AnyOp::LinkedFiles)
                    .collect(),
            )
        },
        TargetId::AiAgent(_)
        | TargetId::AiProvider(_)
        | TargetId::AiConversation(_)
        | TargetId::AiPairing(_)
        | TargetId::AiAudit
        | TargetId::File => None,
    }
}
