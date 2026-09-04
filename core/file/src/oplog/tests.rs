use std::path::PathBuf;

use bevy::feathers::tokens;
use smol_str::{SmolStr, ToSmolStr};
use uuid::Uuid;

use super::*;
use crate::{
    RawValue, RecordId, SndContents, SndNodeData,
    graph::{GraphEdit, GraphEditOperations, GraphId},
    listmap::{ListMapEdit, ListMapEditOperations},
    properties::PropertiesEdit,
};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("snd-oplog-test-{name}-{}", Uuid::new_v4()))
}

fn author() -> ClientId { ClientId::default() }

fn insert(key: &str, value: RawValue) -> OpKind {
    OpKind::Op(AnyOp::Properties(PropertiesEdit::Insert(
        SmolStr::new(key),
        value,
    )))
}

/// Unwraps a `kind`'s inner `PropertiesEdit`, panicking with a useful message on any other shape
/// -- every test here only ever writes `AnyOp::Properties` ops.
fn as_properties_edit(kind: &OpKind) -> &PropertiesEdit<SmolStr, RawValue> {
    let OpKind::Op(AnyOp::Properties(edit)) = kind else {
        panic!("expected an AnyOp::Properties op, got {kind:?}");
    };
    edit
}

#[test]
fn append_then_read_round_trips() {
    let path = temp_path("round-trip");
    let value = RawValue::from_uuid(Uuid::new_v4());

    append(
        path.as_path(),
        author(),
        Domain::Properties,
        TargetId::Properties,
        vec![insert("active_graph", value.clone())],
    )
    .unwrap();

    let records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records.len(), 1);
    let PropertiesEdit::Insert(key, read_back) = as_properties_edit(&records[0].kind) else {
        panic!("expected an Insert op");
    };
    assert_eq!(key.as_str(), "active_graph");
    assert_eq!(read_back, &value);

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn multiple_appends_accumulate_in_seq_order() {
    let path = temp_path("accumulate");
    let a = author();

    for i in 0..3u32 {
        append(
            path.as_path(),
            a,
            Domain::Properties,
            TargetId::Properties,
            vec![insert(&format!("key{i}"), RawValue::from_u32(i))],
        )
        .unwrap();
    }

    let records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records.len(), 3);
    assert!(records.windows(2).all(|w| w[0].seq < w[1].seq));
    for (i, record) in records.iter().enumerate() {
        let PropertiesEdit::Insert(key, value) = as_properties_edit(&record.kind) else {
            panic!("expected an Insert op");
        };
        assert_eq!(key.as_str(), format!("key{i}"));
        assert_eq!(value.as_u32(), Some(i as u32));
    }

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn reading_a_target_with_no_ops_yet_is_empty_not_an_error() {
    let path = temp_path("empty-target");
    append(
        path.as_path(),
        author(),
        Domain::Properties,
        TargetId::Properties,
        vec![insert("a", RawValue::from_bool(true))],
    )
    .unwrap();

    // `Variables` is a different singleton target -- never written to above.
    let records = read_target(path.as_path(), &TargetId::Variables).unwrap();
    assert!(records.is_empty());

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn reading_a_missing_file_is_empty_not_an_error() {
    let path = temp_path("missing");
    let records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert!(records.is_empty());
}

#[test]
fn trailing_partial_write_is_discarded_not_fatal() {
    let path = temp_path("partial-write");
    append(
        path.as_path(),
        author(),
        Domain::Properties,
        TargetId::Properties,
        vec![insert("a", RawValue::from_bool(true))],
    )
    .unwrap();

    // Simulate a crash mid-append: truncate off the footer and part of the index line, leaving
    // a well-formed op line followed by garbage.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.truncate(bytes.len() - FOOTER_LEN - 10);
    bytes.extend_from_slice(b"not valid ron{{{");
    std::fs::write(&path, &bytes).unwrap();

    let (_, lines) = scan(path.as_path()).unwrap();
    // The one real op line survives; the truncated garbage after it is silently discarded.
    assert_eq!(lines.len(), 1);

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn mid_file_corruption_is_a_hard_error() {
    let path = temp_path("mid-corrupt");
    let a = author();
    append(
        path.as_path(),
        a,
        Domain::Properties,
        TargetId::Properties,
        vec![insert("a", RawValue::from_bool(true))],
    )
    .unwrap();
    append(
        path.as_path(),
        a,
        Domain::Properties,
        TargetId::Properties,
        vec![insert("b", RawValue::from_bool(false))],
    )
    .unwrap();

    // Flip a byte inside the *first* op line's key payload -- not the trailing line -- so its
    // checksum no longer matches.
    let mut bytes = std::fs::read(&path).unwrap();
    let needle = b"\"a\"";
    let pos = bytes
        .windows(needle.len())
        .position(|w| w == needle)
        .unwrap();
    bytes[pos + 1] = b'X';
    std::fs::write(&path, &bytes).unwrap();

    let result = scan(path.as_path());
    assert!(matches!(result, Err(OpLogError::Corrupt { .. })));

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn hand_edited_footer_falls_back_to_full_scan() {
    let path = temp_path("bad-footer");
    append(
        path.as_path(),
        author(),
        Domain::Properties,
        TargetId::Properties,
        vec![insert("a", RawValue::from_bool(true))],
    )
    .unwrap();

    // Corrupt just the footer's magic bytes -- the rest of the file (including the op line and
    // the Index line) is still intact.
    let mut bytes = std::fs::read(&path).unwrap();
    let footer_start = bytes.len() - FOOTER_LEN;
    bytes[footer_start] = b'X';
    std::fs::write(&path, &bytes).unwrap();

    // read_target should still succeed via the linear-scan fallback, per "Resilience to
    // hand-editing".
    let records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records.len(), 1);

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn snapshot_and_revision_marker_lines_round_trip() {
    let path = temp_path("snapshot-marker");
    let a = author();
    append(
        path.as_path(),
        a,
        Domain::Properties,
        TargetId::Properties,
        vec![
            insert("a", RawValue::from_bool(true)),
            OpKind::Snapshot("(entries:{})".into()),
            OpKind::RevisionMarker {
                label: "before refactor".into(),
            },
        ],
    )
    .unwrap();

    // The full linear scan sees every line, in file order, including the trailing Index line
    // `append` itself writes (a `domain: Meta, target: File` record like any other, and a
    // genuinely verified line in the log -- `scan`'s job is "every line", not "every domain op")
    // -- nothing is ever physically dropped.
    let (_, scanned) = scan(path.as_path()).unwrap();
    assert_eq!(scanned.len(), 4);
    assert!(matches!(scanned[0].record.kind, OpKind::Op(_)));
    assert!(matches!(scanned[1].record.kind, OpKind::Snapshot(_)));
    assert!(matches!(
        scanned[2].record.kind,
        OpKind::RevisionMarker { .. }
    ));
    assert!(matches!(scanned[3].record.kind, OpKind::Index(_)));

    // The fast index-assisted path returns just what's needed to reconstruct *current state*:
    // the Snapshot supersedes the Op before it (dropped from the index's tail, though still on
    // disk for history/hand-editing resilience), and a RevisionMarker is a labeled checkpoint,
    // not state content, so it's tracked in the Index's own `revision_markers` list rather than
    // being replayed as part of a target's read.
    let records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records.len(), 1);
    assert!(matches!(records[0].kind, OpKind::Snapshot(_)));

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn selective_restore_excludes_only_current_authors_later_ops() {
    let path = temp_path("selective-restore");
    let mine = author();
    let theirs = author();
    let target = TargetId::Variables;
    append(
        &path,
        mine,
        Domain::Variables,
        target.clone(),
        vec![
            OpKind::Snapshot("(entries:{})".into()),
            OpKind::RevisionMarker {
                label: "baseline".into(),
            },
        ],
    )
    .unwrap();
    let marker = revision_history(&path, &target).unwrap()[0].seq;
    append(
        &path,
        mine,
        Domain::Variables,
        target.clone(),
        vec![insert("mine", RawValue::from_bool(true))],
    )
    .unwrap();
    append(
        &path,
        theirs,
        Domain::Variables,
        target.clone(),
        vec![
            insert("theirs", RawValue::from_bool(true)),
            OpKind::RevisionMarker {
                label: "later".into(),
            },
            OpKind::Snapshot(
                ron::ser::to_string(&crate::properties::PropertiesState {
                    entries: [
                        (SmolStr::new("mine"), RawValue::from_bool(true)),
                        (SmolStr::new("theirs"), RawValue::from_bool(true)),
                    ]
                    .into_iter()
                    .collect(),
                })
                .unwrap(),
            ),
        ],
    )
    .unwrap();

    let compensation = compute_selective_restore_ops(&path, &target, marker, mine)
        .unwrap()
        .unwrap();
    assert_eq!(
        compensation,
        vec![AnyOp::Properties(PropertiesEdit::Remove(SmolStr::new(
            "mine"
        )))]
    );

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn logical_purge_advances_dead_before_past_the_retention_window() {
    let a = author();
    let target = TargetId::Properties;

    // Fabricate RETENTION_CAP + 5 snapshots for the same target directly, rather than performing
    // that many real file writes -- `apply_logical_purge` only ever looks at the records/offsets
    // it's handed, so a unit-level call exercises the same logic without the O(n) rewrite cost of
    // going through `append` that many times.
    let mut records = Vec::new();
    let mut offsets = Vec::new();
    for i in 0..(RETENTION_CAP + 5) as u64 {
        records.push(OpRecord::new(
            i,
            a,
            Domain::Properties,
            target.clone(),
            OpKind::Snapshot(format!("state-{i}")),
        ));
        offsets.push(i * 100); // arbitrary, distinct, increasing byte offsets
    }

    let mut index = Index::default();
    index.entry(target.clone());

    apply_logical_purge(&mut index, &records, &offsets);

    // Only the last RETENTION_CAP snapshots should stay live -- `dead_before` should land exactly
    // on the offset of the RETENTION_CAP-th-most-recent one.
    let expected_cutoff = offsets[5];
    assert_eq!(
        index.entries.get(&target).unwrap().dead_before,
        expected_cutoff
    );
}

#[test]
fn logical_purge_leaves_a_target_under_the_cap_untouched() {
    let a = author();
    let target = TargetId::Properties;

    let records: Vec<OpRecord> = (0..10u64)
        .map(|i| {
            OpRecord::new(
                i,
                a,
                Domain::Properties,
                target.clone(),
                OpKind::Snapshot(format!("state-{i}")),
            )
        })
        .collect();
    let offsets: Vec<u64> = (0..10u64).map(|i| i * 100).collect();

    let mut index = Index::default();
    index.entry(target.clone());
    apply_logical_purge(&mut index, &records, &offsets);

    assert_eq!(index.entries.get(&target).unwrap().dead_before, 0);
}

#[test]
fn vacuum_reclaims_purged_bytes_and_preserves_current_state() {
    let path = temp_path("vacuum");
    let a = author();

    // More than RETENTION_CAP *snapshots* (not plain Ops -- `apply_logical_purge` only counts
    // `Snapshot` lines, matching how real saves via `snd_format::write_snd_contents` actually
    // work) to the same singleton target, so real purge-eligible bytes accumulate for `vacuum`
    // to reclaim.
    for i in 0..(RETENTION_CAP + 10) {
        append(
            path.as_path(),
            a,
            Domain::Properties,
            TargetId::Properties,
            vec![OpKind::Snapshot(format!("(entries:{{\"counter\":{i}}})"))],
        )
        .unwrap();
    }

    let size_before = std::fs::metadata(&path).unwrap().len();
    vacuum(path.as_path()).unwrap();
    let size_after = std::fs::metadata(&path).unwrap().len();

    assert!(
        size_after < size_before,
        "vacuum should shrink a file with purge-eligible history"
    );

    // Current state must still read back correctly after compaction.
    let records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    let last = records.last().unwrap();
    let OpKind::Snapshot(state) = &last.kind else {
        panic!("expected a Snapshot op");
    };
    assert_eq!(
        state,
        &format!("(entries:{{\"counter\":{}}})", RETENTION_CAP + 9)
    );

    // No stale orphaned Index lines should have accumulated or survived compaction.
    let (_, scanned) = scan(path.as_path()).unwrap();
    let index_line_count = scanned
        .iter()
        .filter(|line| matches!(line.record.kind, OpKind::Index(_)))
        .count();
    assert_eq!(index_line_count, 1);

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn snd_contents_round_trips_through_every_domain() {
    let path = temp_path("snd-contents");
    let mut contents = SndContents::default();

    // Graph: one node, one attribute.
    let graph_id: GraphId = GraphId::new_v4();
    let node_id = crate::GraphNodeId::new_v4();
    contents.graph.entry(graph_id).or_insert_with(Vec::new);
    let mut graph_ops = GraphEditOperations::new();
    graph_ops.push(GraphEdit::AddGraphNode(node_id, SndNodeData(vec![1, 2, 3])));
    graph_ops.push(GraphEdit::UpdateAttribute(
        SmolStr::new("name"),
        RawValue::from_string("my graph"),
    ));
    let checksum = contents.graph.checksum();
    contents
        .graph
        .revise(graph_id, checksum, graph_ops)
        .unwrap();

    // Themes: one custom theme record with a color token attribute. `ListMapId` (the database's
    // own record id) is always `Uuid`, independent of the K/K2/V generic params, which just
    // describe the shape of a record's *internal* entries.
    let theme_id: RecordId = Uuid::new_v4();
    (*contents.themes).entry(theme_id).or_insert_with(Vec::new);
    let mut theme_ops = ListMapEditOperations::new();
    theme_ops.push(ListMapEdit::UpdateAttribute(
        tokens::WINDOW_BG.to_smolstr(),
        RawValue::from_string("1e1e2eff"),
    ));
    let checksum = contents.themes.checksum();
    contents
        .themes
        .revise(theme_id, checksum, theme_ops)
        .unwrap();

    // Profiles: one profile record with a setting.
    let profile_id: RecordId = Uuid::new_v4();
    (*contents.profiles)
        .entry(profile_id)
        .or_insert_with(Vec::new);
    let mut profile_ops = ListMapEditOperations::new();
    profile_ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new("zoom_sensitivity"),
        RawValue::from_f32(1.5),
    ));
    let checksum = contents.profiles.checksum();
    contents
        .profiles
        .revise(profile_id, checksum, profile_ops)
        .unwrap();

    // Executions: one execution record.
    let execution_id: RecordId = Uuid::new_v4();
    (*contents.executions)
        .entry(execution_id)
        .or_insert_with(Vec::new);
    let mut execution_ops = ListMapEditOperations::new();
    execution_ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new("record"),
        RawValue::from_string("ok"),
    ));
    let checksum = contents.executions.checksum();
    contents
        .executions
        .revise(execution_id, checksum, execution_ops)
        .unwrap();

    // Properties (file-wide singleton bag).
    let checksum = contents.properties.checksum();
    contents
        .properties
        .apply(checksum, {
            let mut ops = crate::properties::PropertiesEditOperations::new();
            ops.push(PropertiesEdit::Insert(
                SmolStr::new("active_graph"),
                RawValue::from_uuid(graph_id),
            ));
            ops
        })
        .unwrap();

    // Variables (file-wide singleton pool).
    let checksum = contents.variables.checksum();
    contents
        .variables
        .apply(checksum, {
            let mut ops = crate::properties::PropertiesEditOperations::new();
            ops.push(PropertiesEdit::Insert(
                SmolStr::new("variables.0.name"),
                RawValue::from_string("my_var"),
            ));
            ops
        })
        .unwrap();

    write_snd_contents(path.as_path(), &contents, author()).unwrap();
    let read_back = read_snd_contents(path.as_path()).unwrap();

    let graph_state = read_back.graph.current_revision_state(graph_id).unwrap();
    assert_eq!(
        graph_state.nodes.get(&node_id),
        Some(&SndNodeData(vec![1, 2, 3]))
    );
    assert_eq!(
        graph_state
            .attributes
            .get("name")
            .and_then(RawValue::as_str),
        Some("my graph")
    );

    let theme_state = read_back.themes.current_revision_state(theme_id).unwrap();
    assert_eq!(
        theme_state
            .attributes
            .get("feathers.window.bg")
            .and_then(RawValue::as_str),
        Some("1e1e2eff")
    );

    let profile_state = read_back
        .profiles
        .current_revision_state(profile_id)
        .unwrap();
    assert_eq!(
        profile_state
            .attributes
            .get("zoom_sensitivity")
            .and_then(RawValue::as_f32),
        Some(1.5)
    );

    let execution_state = read_back
        .executions
        .current_revision_state(execution_id)
        .unwrap();
    assert_eq!(
        execution_state
            .attributes
            .get("record")
            .and_then(RawValue::as_str),
        Some("ok")
    );

    assert_eq!(
        read_back
            .properties
            .entry(&SmolStr::new("active_graph"))
            .and_then(RawValue::as_uuid),
        Some(graph_id)
    );
    assert_eq!(
        read_back
            .variables
            .entry(&SmolStr::new("variables.0.name"))
            .and_then(RawValue::as_str),
        Some("my_var")
    );

    let checksum = contents.linked_files.checksum();
    contents
        .linked_files
        .apply(checksum, {
            let mut ops = crate::properties::PropertiesEditOperations::new();
            ops.push(PropertiesEdit::Insert(
                0,
                std::path::PathBuf::from("textures/albedo.png"),
            ));
            ops
        })
        .unwrap();
    write_snd_contents(path.as_path(), &contents, author()).unwrap();
    let read_back = read_snd_contents(path.as_path()).unwrap();
    assert_eq!(
        read_back.linked_files.entry(&0),
        Some(&std::path::PathBuf::from("textures/albedo.png"))
    );

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}

#[test]
fn graph_state_diff_restores_current_to_a_target_state() {
    use crate::{SndConnection, SndConnectionQuality, graph::GraphState};

    let node_a = crate::GraphNodeId::new_v4();
    let node_b = crate::GraphNodeId::new_v4();
    let node_c = crate::GraphNodeId::new_v4();

    // "current": nodes a, b linked, one attribute, one node_meta entry on a.
    let mut current = GraphState::<SndNodeData, SndConnection>::default();
    current.nodes.insert(node_a, SndNodeData(vec![1]));
    current.nodes.insert(node_b, SndNodeData(vec![2]));
    current.links.push((
        node_a,
        node_b,
        SndConnection {
            from_port: "out".into(),
            to_port:   "in".into(),
            quality:   SndConnectionQuality::Solid,
        },
    ));
    current
        .attributes
        .insert(SmolStr::new("name"), RawValue::from_string("current"));
    current
        .node_meta
        .entry(node_a)
        .or_default()
        .insert(SmolStr::new("x"), RawValue::from_f32(1.0));

    // "target" (what we're restoring back to): b is gone, c is new and unlinked, a's data
    // changed, the attribute changed, and a's node_meta entry is gone.
    let mut target = GraphState::<SndNodeData, SndConnection>::default();
    target.nodes.insert(node_a, SndNodeData(vec![99]));
    target.nodes.insert(node_c, SndNodeData(vec![3]));
    target
        .attributes
        .insert(SmolStr::new("name"), RawValue::from_string("target"));

    let diff = current.diff(&target);

    // Applying the diff to a state seeded from `current` should land exactly on `target`.
    let mut restored = GraphState::<SndNodeData, SndConnection>::default();
    restored.apply(&current.as_operations()).unwrap();
    restored.apply(&diff).unwrap();

    assert_eq!(restored, target);
}

#[test]
fn listmap_state_diff_restores_current_to_a_target_state() {
    use crate::listmap::ListMapState;

    let mut current = ListMapState::<SmolStr, SmolStr, RawValue>::default();
    current
        .entries
        .entry(SmolStr::new("a"))
        .or_default()
        .insert(SmolStr::new("k1"), RawValue::from_u32(1));
    current
        .entries
        .entry(SmolStr::new("b"))
        .or_default()
        .insert(SmolStr::new("k2"), RawValue::from_u32(2));
    current
        .attributes
        .insert(SmolStr::new("label"), RawValue::from_string("current"));

    let mut target = ListMapState::<SmolStr, SmolStr, RawValue>::default();
    target
        .entries
        .entry(SmolStr::new("a"))
        .or_default()
        .insert(SmolStr::new("k1"), RawValue::from_u32(100));
    target
        .entries
        .entry(SmolStr::new("c"))
        .or_default()
        .insert(SmolStr::new("k3"), RawValue::from_u32(3));
    target
        .attributes
        .insert(SmolStr::new("label"), RawValue::from_string("target"));

    let diff = current.diff(&target);

    let mut restored = ListMapState::<SmolStr, SmolStr, RawValue>::default();
    restored.apply(&current.as_operations()).unwrap();
    restored.apply(&diff).unwrap();

    assert_eq!(restored, target);
}

#[test]
fn properties_state_diff_restores_current_to_a_target_state() {
    use crate::properties::PropertiesState;

    let mut current = PropertiesState::<SmolStr, RawValue>::default();
    current
        .entries
        .insert(SmolStr::new("a"), RawValue::from_u32(1));
    current
        .entries
        .insert(SmolStr::new("b"), RawValue::from_u32(2));

    let mut target = PropertiesState::<SmolStr, RawValue>::default();
    target
        .entries
        .insert(SmolStr::new("a"), RawValue::from_u32(99));
    target
        .entries
        .insert(SmolStr::new("c"), RawValue::from_u32(3));

    let diff = current.diff(&target);

    let mut restored = PropertiesState::<SmolStr, RawValue>::default();
    restored.apply(&current.as_operations()).unwrap();
    restored.apply(&diff).unwrap();

    assert_eq!(restored, target);
}

#[test]
fn compute_restore_ops_round_trips_through_ron() {
    use crate::properties::PropertiesState;

    let mut current = PropertiesState::<SmolStr, RawValue>::default();
    current
        .entries
        .insert(SmolStr::new("a"), RawValue::from_u32(1));
    let mut target_state = PropertiesState::<SmolStr, RawValue>::default();
    target_state
        .entries
        .insert(SmolStr::new("a"), RawValue::from_u32(42));

    let current_ron = ron::ser::to_string(&current).unwrap();
    let target_ron = ron::ser::to_string(&target_state).unwrap();

    let ops = compute_restore_ops(&TargetId::Properties, &current_ron, &target_ron).unwrap();
    assert_eq!(ops.len(), 1);
    assert!(
        matches!(&ops[0], AnyOp::Properties(PropertiesEdit::Insert(key, value)) if key == "a" && value.as_u32() == Some(42))
    );

    // Meta bookkeeping is never a restore target.
    assert!(compute_restore_ops(&TargetId::File, &current_ron, &target_ron).is_none());
}

#[test]
fn compress_and_decompress_round_trip() {
    let original = b"(format_version:1)\n(seq:1,domain:Properties,...)\n".to_vec();
    let compressed = compress(&original).unwrap();
    assert!(
        is_compressed(&compressed),
        "compressed output should start with zstd's magic bytes"
    );
    assert_ne!(compressed, original);
    let decompressed = decompress(&compressed).unwrap();
    assert_eq!(decompressed, original);
}

#[test]
fn set_compressed_round_trips_a_populated_file() {
    let path = temp_path("compression");
    let a = author();

    for i in 0..5u32 {
        append(
            path.as_path(),
            a,
            Domain::Properties,
            TargetId::Properties,
            vec![insert(&format!("key{i}"), RawValue::from_u32(i))],
        )
        .unwrap();
    }

    assert!(!is_path_compressed(path.as_path()).unwrap());
    let plain_records = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(plain_records.len(), 5);

    set_compressed(path.as_path(), true).unwrap();
    assert!(is_path_compressed(path.as_path()).unwrap());

    // Every existing read path (fast index-assisted and full linear scan alike) should still
    // work transparently against a compressed file.
    let records_via_read_target = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records_via_read_target.len(), 5);
    let (_, scanned) = scan(path.as_path()).unwrap();
    assert_eq!(scanned.len(), 6); // 5 ops + the trailing Index line

    // A further append while compressed should stay compressed (preserves the file's existing
    // preference rather than silently reverting to plain).
    append(
        path.as_path(),
        a,
        Domain::Properties,
        TargetId::Properties,
        vec![insert("key5", RawValue::from_u32(5))],
    )
    .unwrap();
    assert!(is_path_compressed(path.as_path()).unwrap());
    let records_after_append = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records_after_append.len(), 6);

    // Switching back to plain should also round-trip correctly.
    set_compressed(path.as_path(), false).unwrap();
    assert!(!is_path_compressed(path.as_path()).unwrap());
    let records_after_revert = read_target(path.as_path(), &TargetId::Properties).unwrap();
    assert_eq!(records_after_revert.len(), 6);

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(crate::lock_path_for(&path)).ok();
}
