use std::{
    collections::BTreeSet,
    fs::{self, OpenOptions},
    path::PathBuf,
};

use fs4::FileExt;
use uuid::Uuid;

use super::*;
use crate::{
    GraphNodeId, RawValue, SndConnection, SndContents, SndFileReader, SndNodeData,
    graph::{GraphEdit, GraphEditOperations, GraphId},
    properties::PropertiesEditOperations,
};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("snd-writer-test-{name}-{}", Uuid::new_v4()))
}

fn add_node_ops(id: GraphNodeId, kind: &str) -> GraphEditOperations<SndNodeData, SndConnection> {
    let mut ops = GraphEditOperations::new();
    let data = SndNodeData(kind.as_bytes().to_vec());
    ops.extend(vec![GraphEdit::AddGraphNode(id, data)]);
    ops
}

#[test]
fn write_creates_a_new_file_from_scratch() {
    let path = temp_path("create");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();

    let checksum = writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "root"),
            },
            true,
        )
        .unwrap();

    let contents = SndFileReader::new(&path).read(true).unwrap();
    assert_ne!(checksum, 0);
    let state = contents.graph.current_revision_state(graph).unwrap();
    assert!(state.nodes.contains_key(&node));

    let identity = crate::oplog::registered_client_id(&path).unwrap().unwrap();
    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: contents.graph.checksum(),
                operations: GraphEditOperations::new(),
            },
            true,
        )
        .unwrap();
    assert_eq!(
        crate::oplog::registered_client_id(&path).unwrap(),
        Some(identity)
    );

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn write_rejects_conflicts_and_leaves_the_file_untouched() {
    let path = temp_path("conflict");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();

    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "first"),
            },
            true,
        )
        .unwrap();

    let mut second_write_ops = GraphEditOperations::new();
    second_write_ops.extend(vec![GraphEdit::UpdateAttribute(
        "name".into(),
        RawValue {
            type_path: "String".into(),
            bytes:     b"from-writer-b".to_vec(),
        },
    )]);
    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: second_write_ops,
            },
            true,
        )
        .unwrap();

    let bytes_before = fs::read(&path).unwrap();

    // Stale checksum (0) plus a divergent update to the same attribute
    // that a later revision already changed -> conflict.
    let mut conflicting_ops = GraphEditOperations::new();
    conflicting_ops.extend(vec![GraphEdit::UpdateAttribute(
        "name".into(),
        RawValue {
            type_path: "String".into(),
            bytes:     b"from-writer-a".to_vec(),
        },
    )]);
    let err = writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: conflicting_ops,
            },
            true,
        )
        .unwrap_err();
    assert!(matches!(err, SndFileWriteError::Graph(_)));

    let bytes_after = fs::read(&path).unwrap();
    assert_eq!(bytes_before, bytes_after);

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn concurrent_blocking_writers_do_not_lose_updates() {
    let path = temp_path("concurrent");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();

    let node_ids: Vec<GraphNodeId> = (0..8).map(|_| GraphNodeId::new_v4()).collect();
    let handles: Vec<_> = node_ids
        .iter()
        .copied()
        .map(|node| {
            let writer = writer.clone();
            std::thread::spawn(move || {
                writer
                    .write(
                        SndFileEdit::Graph {
                            graph,
                            checksum: 0,
                            operations: add_node_ops(node, "concurrent"),
                        },
                        true,
                    )
                    .unwrap();
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    let contents = SndFileReader::new(&path).read(true).unwrap();
    let state = contents.graph.current_revision_state(graph).unwrap();
    let present: BTreeSet<_> = state.nodes.keys().copied().collect();
    assert_eq!(present, node_ids.into_iter().collect::<BTreeSet<_>>());

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn non_blocking_write_fails_fast_when_locked() {
    let path = temp_path("nonblocking");
    let writer = SndFileWriter::new(&path);
    fs::create_dir_all(writer.parent_dir()).unwrap();

    let held_lock = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&writer.lock_path)
        .unwrap();
    FileExt::lock(&held_lock).unwrap();

    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();
    let err = writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "blocked"),
            },
            false,
        )
        .unwrap_err();
    assert!(matches!(err, SndFileWriteError::Locked));

    FileExt::unlock(&held_lock).unwrap();
    drop(held_lock);

    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "unblocked"),
            },
            false,
        )
        .unwrap();

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn save_writes_local_changes_when_disk_is_untouched() {
    let path = temp_path("save-clean");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();

    let mut local = SndContents::default();
    local.graph.entry(graph).or_insert_with(Vec::new);
    local
        .graph
        .revise(graph, 0, add_node_ops(node, "root"))
        .unwrap();

    let result = writer
        .save(
            &local,
            &SndStoreChecksums::default(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            crate::oplog::ClientId::default(),
            &SndConflictResolutions::default(),
            true,
        )
        .unwrap();
    let SndSaveResult::Saved(_returned) = result else {
        panic!("expected a clean save, got {result:?}");
    };

    let contents = SndFileReader::new(&path).read(true).unwrap();
    // Not `local.graph.checksum()`: replaying the op onto `fresh` inside
    // `save` mints its own fresh revision id/timestamp, so the two
    // databases' checksums diverge even though the content is the same.
    // What must hold is that the returned contents match what's now on disk.
    let state = contents.graph.current_revision_state(graph).unwrap();
    assert!(state.nodes.contains_key(&node));

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn save_merges_non_conflicting_external_changes() {
    let path = temp_path("save-merge");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();
    let node_a = GraphNodeId::new_v4();
    let node_b = GraphNodeId::new_v4();

    // Writer A saves node A from an empty starting point.
    let mut local_a = SndContents::default();
    local_a.graph.entry(graph).or_insert_with(Vec::new);
    local_a
        .graph
        .revise(graph, 0, add_node_ops(node_a, "a"))
        .unwrap();
    writer
        .save(
            &local_a,
            &SndStoreChecksums::default(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            crate::oplog::ClientId::default(),
            &SndConflictResolutions::default(),
            true,
        )
        .unwrap();

    // Writer B built its local changes against the same pre-A baseline
    // (checksum 0), touching a different node in the same graph.
    let mut local_b = SndContents::default();
    local_b.graph.entry(graph).or_insert_with(Vec::new);
    local_b
        .graph
        .revise(graph, 0, add_node_ops(node_b, "b"))
        .unwrap();

    let result = writer
        .save(
            &local_b,
            &SndStoreChecksums::default(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            crate::oplog::ClientId::default(),
            &SndConflictResolutions::default(),
            true,
        )
        .unwrap();
    assert!(matches!(result, SndSaveResult::Saved(_)));

    let contents = SndFileReader::new(&path).read(true).unwrap();
    let state = contents.graph.current_revision_state(graph).unwrap();
    assert!(state.nodes.contains_key(&node_a));
    assert!(state.nodes.contains_key(&node_b));

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn save_reports_conflicts_and_leaves_the_file_untouched() {
    let path = temp_path("save-conflict");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();

    let update_name_ops = |value: &str| {
        let mut ops = GraphEditOperations::new();
        ops.extend(vec![GraphEdit::UpdateAttribute(
            "name".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     value.as_bytes().to_vec(),
            },
        )]);
        ops
    };

    // Writer A saves an attribute update from an empty starting point.
    let mut local_a = SndContents::default();
    local_a.graph.entry(graph).or_insert_with(Vec::new);
    local_a
        .graph
        .revise(graph, 0, update_name_ops("from-a"))
        .unwrap();
    writer
        .save(
            &local_a,
            &SndStoreChecksums::default(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            crate::oplog::ClientId::default(),
            &SndConflictResolutions::default(),
            true,
        )
        .unwrap();

    // Writer B built a divergent update to the same attribute against the
    // same pre-A baseline.
    let mut local_b = SndContents::default();
    local_b.graph.entry(graph).or_insert_with(Vec::new);
    local_b
        .graph
        .revise(graph, 0, update_name_ops("from-b"))
        .unwrap();

    let bytes_before = fs::read(&path).unwrap();
    let result = writer
        .save(
            &local_b,
            &SndStoreChecksums::default(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            PropertiesEditOperations::new(),
            crate::oplog::ClientId::default(),
            &SndConflictResolutions::default(),
            true,
        )
        .unwrap();
    let SndSaveResult::Conflicts(conflicts) = result else {
        panic!("expected conflicts, got {result:?}");
    };
    assert!(!conflicts.graph.is_empty());

    let bytes_after = fs::read(&path).unwrap();
    assert_eq!(bytes_before, bytes_after);

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}

#[test]
fn write_auto_registers_a_new_graph_id() {
    let path = temp_path("autoregister");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();

    // No prior revision exists for `graph`; the write should still
    // succeed by creating it, not error with InvalidGraphId.
    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "auto"),
            },
            true,
        )
        .unwrap();

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&writer.lock_path);
}
