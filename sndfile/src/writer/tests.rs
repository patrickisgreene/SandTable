use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    path::PathBuf,
};

use fs4::FileExt;
use smol_str::SmolStr;
use uuid::Uuid;

use super::*;
use crate::{
    GraphNodeId, SndConnection, SndContents, SndData,
    graph::{GraphEdit, GraphEditOperations, GraphId},
};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("snd-writer-test-{name}-{}", Uuid::new_v4()))
}

fn add_node_ops(
    id: GraphNodeId,
    kind: &str,
) -> GraphEditOperations<BTreeMap<SmolStr, SndData>, SndConnection> {
    let mut ops = GraphEditOperations::new();
    let mut map = BTreeMap::new();
    map.insert("kind".into(), SndData::String(kind.into()));
    ops.extend(vec![GraphEdit::AddGraphNode(id, map)]);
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

    let bytes = fs::read(&path).unwrap();
    let contents: SndContents = bincode::deserialize(&bytes).unwrap();
    assert_eq!(contents.graph.checksum(), checksum);
    let state = contents.graph.current_revision_state(graph).unwrap();
    assert!(state.nodes.contains_key(&node));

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
        SndData::String("from-writer-b".to_string()),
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
        SndData::String("from-writer-a".to_string()),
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

    let bytes = fs::read(&path).unwrap();
    let contents: SndContents = bincode::deserialize(&bytes).unwrap();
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
