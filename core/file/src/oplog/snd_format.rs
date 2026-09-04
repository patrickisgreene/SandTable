use std::{collections::BTreeMap, path::Path};

use smol_str::SmolStr;

use super::{
    AnyOp, ClientId, Domain, OpEntry, OpKind, OpLogError, TargetId, append_many,
    append_many_locked, decompress, is_compressed, replace_many_locked, scan, scan_bytes,
};

/// One changed target committed by a successful whole-workspace save.
pub struct TargetRevision {
    pub domain:     Domain,
    pub target:     TargetId,
    pub operations: Vec<AnyOp>,
    pub label:      String,
    pub checkpoint: bool,
}

/// Appends fine-grained edits, an automatic checkpoint, and a cache snapshot for every changed
/// target. The caller already owns the file lock and has resolved merge conflicts.
pub(crate) fn append_revisions_locked(
    path: &Path,
    contents: &SndContents,
    author: ClientId,
    revisions: Vec<TargetRevision>,
) -> Result<(), OpLogError> {
    if revisions.is_empty() {
        return Ok(());
    }
    let (_, existing) = scan(path)?;
    let mut entries = Vec::new();
    if !existing
        .iter()
        .any(|line| matches!(line.record.kind, OpKind::ClientRegistration(id) if id == author))
    {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Meta,
            target: TargetId::File,
            kind: OpKind::ClientRegistration(author),
        });
    }
    for revision in revisions {
        for operation in revision.operations {
            entries.push(OpEntry {
                author,
                actor: None,
                action: None,
                domain: revision.domain,
                target: revision.target.clone(),
                kind: OpKind::Op(operation),
            });
        }
        if revision.checkpoint {
            entries.push(OpEntry {
                author,
                actor: None,
                action: None,
                domain: revision.domain,
                target: revision.target.clone(),
                kind: OpKind::RevisionMarker {
                    label: revision.label,
                },
            });
        }
        if let Some(snapshot) = snapshot_for_target(contents, &revision.target) {
            entries.push(OpEntry {
                author,
                actor: None,
                action: None,
                domain: revision.domain,
                target: revision.target,
                kind: OpKind::Snapshot(snapshot),
            });
        }
    }
    append_many_locked(path, entries)
}

fn snapshot_for_target(contents: &SndContents, target: &TargetId) -> Option<String> {
    match target {
        TargetId::Graph(id) => {
            ron::ser::to_string(&contents.graph.current_revision_state(*id).ok()?).ok()
        },
        TargetId::Theme(id) => {
            ron::ser::to_string(&contents.themes.current_revision_state(*id).ok()?).ok()
        },
        TargetId::Profile(id) => {
            ron::ser::to_string(&contents.profiles.current_revision_state(*id).ok()?).ok()
        },
        TargetId::Execution(id) => {
            ron::ser::to_string(&contents.executions.current_revision_state(*id).ok()?).ok()
        },
        TargetId::Variables => ron::ser::to_string(contents.variables.state()).ok(),
        TargetId::Properties => ron::ser::to_string(contents.properties.state()).ok(),
        TargetId::LinkedFiles => ron::ser::to_string(contents.linked_files.state()).ok(),
        TargetId::AiAgent(id) => ron::ser::to_string(contents.ai.agents.get(id)?).ok(),
        TargetId::AiProvider(id) => ron::ser::to_string(contents.ai.providers.get(id)?).ok(),
        TargetId::AiConversation(id) => {
            ron::ser::to_string(contents.ai.conversations.get(id)?).ok()
        },
        TargetId::AiPairing(id) => ron::ser::to_string(contents.ai.pairings.get(id)?).ok(),
        TargetId::AiAudit => ron::ser::to_string(&contents.ai.audit).ok(),
        TargetId::File => None,
    }
}
use crate::{
    RawValue, RecordId, SndConnection, SndContents, SndNodeData, graph::GraphState,
    listmap::ListMapState, properties::PropertiesState,
};

/// Writes every populated target across every domain to `path`, each as exactly one `Snapshot`
/// op capturing that target's full current materialized state -- not yet a faithful op-by-op
/// history (that's M6's compensating-restore work); this gets real save/load working end-to-end
/// through the new format first.
pub fn write_snd_contents(
    path: &Path,
    contents: &SndContents,
    author: ClientId,
) -> Result<(), OpLogError> {
    append_many(path, entries_for_contents(path, contents, author)?)
}

/// Returns the file's registered shared writer identity, if it has been
/// initialized. A new writer creates the registration during its first save.
pub fn registered_client_id(path: &Path) -> Result<Option<ClientId>, OpLogError> {
    let (_, lines) = scan(path)?;
    Ok(lines.iter().find_map(|line| match line.record.kind {
        OpKind::ClientRegistration(id) => Some(id),
        _ => None,
    }))
}

/// Lock-held form of [`write_snd_contents`]. The file façade uses this while
/// it already owns the sidecar lock for a read-modify-write transaction.
pub(crate) fn write_snd_contents_locked(
    path: &Path,
    contents: &SndContents,
    author: ClientId,
) -> Result<(), OpLogError> {
    append_many_locked(path, entries_for_contents(path, contents, author)?)
}

/// Lock-held full replacement for asset saves. Unlike an edit append, absent
/// targets are intentionally omitted from the new file.
pub(crate) fn replace_snd_contents_locked(
    path: &Path,
    contents: &SndContents,
    author: ClientId,
) -> Result<(), OpLogError> {
    let mut entries = entries_for_contents(path, contents, author)?;
    if !entries
        .iter()
        .any(|entry| matches!(entry.kind, OpKind::ClientRegistration(_)))
    {
        entries.insert(
            0,
            OpEntry {
                author,
                actor: None,
                action: None,
                domain: Domain::Meta,
                target: TargetId::File,
                kind: OpKind::ClientRegistration(author),
            },
        );
    }
    replace_many_locked(path, entries)
}

fn entries_for_contents(
    path: &Path,
    contents: &SndContents,
    author: ClientId,
) -> Result<Vec<OpEntry>, OpLogError> {
    let mut entries = Vec::new();

    let (_, existing) = scan(path)?;
    if !existing
        .iter()
        .any(|line| matches!(line.record.kind, OpKind::ClientRegistration(_)))
    {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Meta,
            target: TargetId::File,
            kind: OpKind::ClientRegistration(author),
        });
    }

    for graph_id in contents.graph.graph_ids() {
        let Ok(state) = contents.graph.current_revision_state(graph_id) else {
            continue;
        };
        let ron = ron::ser::to_string(&state).unwrap_or_default();
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Graph,
            target: TargetId::Graph(graph_id),
            kind: OpKind::Snapshot(ron),
        });
    }

    for id in contents.themes.map_ids() {
        let Ok(state) = contents.themes.current_revision_state(id) else {
            continue;
        };
        let ron = ron::ser::to_string(&state).unwrap_or_default();
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Themes,
            target: TargetId::Theme(id),
            kind: OpKind::Snapshot(ron),
        });
    }

    for id in contents.profiles.map_ids() {
        let Ok(state) = contents.profiles.current_revision_state(id) else {
            continue;
        };
        let ron = ron::ser::to_string(&state).unwrap_or_default();
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Profiles,
            target: TargetId::Profile(id),
            kind: OpKind::Snapshot(ron),
        });
    }

    for id in contents.executions.map_ids() {
        let Ok(state) = contents.executions.current_revision_state(id) else {
            continue;
        };
        let ron = ron::ser::to_string(&state).unwrap_or_default();
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Executions,
            target: TargetId::Execution(id),
            kind: OpKind::Snapshot(ron),
        });
    }

    entries.push(OpEntry {
        author,
        actor: None,
        action: None,
        domain: Domain::Properties,
        target: TargetId::Properties,
        kind: OpKind::Snapshot(
            ron::ser::to_string(contents.properties.state()).unwrap_or_default(),
        ),
    });

    for (id, profile) in &contents.ai.agents {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Ai,
            target: TargetId::AiAgent(*id),
            kind: OpKind::Snapshot(ron::ser::to_string(profile).unwrap_or_default()),
        });
    }
    for (id, profile) in &contents.ai.providers {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Ai,
            target: TargetId::AiProvider(*id),
            kind: OpKind::Snapshot(ron::ser::to_string(profile).unwrap_or_default()),
        });
    }
    for (id, conversation) in &contents.ai.conversations {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Ai,
            target: TargetId::AiConversation(*id),
            kind: OpKind::Snapshot(ron::ser::to_string(conversation).unwrap_or_default()),
        });
    }
    for (id, pairing) in &contents.ai.pairings {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Ai,
            target: TargetId::AiPairing(*id),
            kind: OpKind::Snapshot(ron::ser::to_string(pairing).unwrap_or_default()),
        });
    }
    if !contents.ai.audit.is_empty() {
        entries.push(OpEntry {
            author,
            actor: None,
            action: None,
            domain: Domain::Ai,
            target: TargetId::AiAudit,
            kind: OpKind::Snapshot(ron::ser::to_string(&contents.ai.audit).unwrap_or_default()),
        });
    }

    entries.push(OpEntry {
        author,
        actor: None,
        action: None,
        domain: Domain::Variables,
        target: TargetId::Variables,
        kind: OpKind::Snapshot(ron::ser::to_string(contents.variables.state()).unwrap_or_default()),
    });

    entries.push(OpEntry {
        author,
        actor: None,
        action: None,
        domain: Domain::LinkedFiles,
        target: TargetId::LinkedFiles,
        kind: OpKind::Snapshot(
            ron::ser::to_string(contents.linked_files.state()).unwrap_or_default(),
        ),
    });

    Ok(entries)
}

type Graph = GraphState<SndNodeData, SndConnection>;
type Theme = ListMapState<SmolStr, SmolStr, RawValue>;
type Profile = ListMapState<RecordId, SmolStr, RawValue>;
type Execution = ListMapState<RecordId, SmolStr, RawValue>;
type Properties = PropertiesState<SmolStr, RawValue>;
type LinkedFiles = PropertiesState<usize, std::path::PathBuf>;

/// Reads `path` back into a fresh [`SndContents`] -- the inverse of [`write_snd_contents`].
/// Missing file reads as `SndContents::default()`, matching the file façade's convention.
pub fn read_snd_contents(path: &Path) -> Result<SndContents, OpLogError> {
    let bytes = super::read_raw(path)?;
    read_snd_contents_from_bytes(&bytes)
}

/// Materializes contents from raw on-disk bytes, including transparent zstd
/// decompression. This is the decoder used by the Bevy asset loader.
pub fn read_snd_contents_from_bytes(bytes: &[u8]) -> Result<SndContents, OpLogError> {
    let bytes = if is_compressed(bytes) {
        decompress(bytes)?
    } else {
        bytes.to_vec()
    };
    let (_, lines) = scan_bytes(&bytes)?;

    // Keep only each target's *latest* Snapshot -- see `read_target`'s own doc comment for why
    // naively folding every historical snapshot in sequence would be wrong.
    let mut latest: BTreeMap<TargetId, String> = BTreeMap::new();
    for line in &lines {
        if let OpKind::Snapshot(state) = &line.record.kind {
            latest.insert(line.record.target.clone(), state.clone());
        }
    }

    let mut contents = SndContents::default();
    for (target, state_ron) in latest {
        match target {
            TargetId::Graph(id) => {
                let Ok(state) = ron::de::from_str::<Graph>(&state_ron) else {
                    continue;
                };
                contents.graph.entry(id).or_insert_with(Vec::new);
                let checksum = contents.graph.checksum();
                let _ = contents.graph.revise(id, checksum, state.as_operations());
            },
            TargetId::Theme(id) => {
                let Ok(state) = ron::de::from_str::<Theme>(&state_ron) else {
                    continue;
                };
                (*contents.themes).entry(id).or_insert_with(Vec::new);
                let checksum = contents.themes.checksum();
                let _ = contents.themes.revise(id, checksum, state.as_operations());
            },
            TargetId::Profile(id) => {
                let Ok(state) = ron::de::from_str::<Profile>(&state_ron) else {
                    continue;
                };
                (*contents.profiles).entry(id).or_insert_with(Vec::new);
                let checksum = contents.profiles.checksum();
                let _ = contents
                    .profiles
                    .revise(id, checksum, state.as_operations());
            },
            TargetId::Execution(id) => {
                let Ok(state) = ron::de::from_str::<Execution>(&state_ron) else {
                    continue;
                };
                (*contents.executions).entry(id).or_insert_with(Vec::new);
                let checksum = contents.executions.checksum();
                let _ = contents
                    .executions
                    .revise(id, checksum, state.as_operations());
            },
            TargetId::Properties => {
                let Ok(state) = ron::de::from_str::<Properties>(&state_ron) else {
                    continue;
                };
                let checksum = contents.properties.checksum();
                let _ = contents.properties.apply(checksum, state.as_operations());
            },
            TargetId::Variables => {
                let Ok(state) = ron::de::from_str::<Properties>(&state_ron) else {
                    continue;
                };
                let checksum = contents.variables.checksum();
                let _ = contents.variables.apply(checksum, state.as_operations());
            },
            TargetId::LinkedFiles => {
                let Ok(state) = ron::de::from_str::<LinkedFiles>(&state_ron) else {
                    continue;
                };
                let checksum = contents.linked_files.checksum();
                let _ = contents.linked_files.apply(checksum, state.as_operations());
            },
            TargetId::AiAgent(id) => {
                if let Ok(value) = ron::de::from_str(&state_ron) {
                    contents.ai.agents.insert(id, value);
                }
            },
            TargetId::AiProvider(id) => {
                if let Ok(value) = ron::de::from_str(&state_ron) {
                    contents.ai.providers.insert(id, value);
                }
            },
            TargetId::AiConversation(id) => {
                if let Ok(value) = ron::de::from_str(&state_ron) {
                    contents.ai.conversations.insert(id, value);
                }
            },
            TargetId::AiPairing(id) => {
                if let Ok(value) = ron::de::from_str(&state_ron) {
                    contents.ai.pairings.insert(id, value);
                }
            },
            TargetId::AiAudit => {
                if let Ok(value) = ron::de::from_str(&state_ron) {
                    contents.ai.audit = value;
                }
            },
            TargetId::File => {},
        }
    }

    Ok(contents)
}
