use std::{
    fs::{self, OpenOptions},
    path::PathBuf,
    sync::Arc,
};

use fs4::FileExt;
use uuid::Uuid;

use super::*;
use crate::{
    GraphNodeId, SndConnection, SndFileEdit, SndFileWriter, SndNodeData,
    graph::{GraphEdit, GraphEditOperations, GraphId},
};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("snd-reader-test-{name}-{}", Uuid::new_v4()))
}

fn add_node_ops(id: GraphNodeId, kind: &str) -> GraphEditOperations<SndNodeData, SndConnection> {
    let mut ops = GraphEditOperations::new();
    let data = SndNodeData(kind.as_bytes().to_vec());
    ops.extend(vec![GraphEdit::AddGraphNode(id, data)]);
    ops
}

#[test]
fn read_returns_default_for_a_missing_file() {
    let path = temp_path("missing");
    let reader = SndFileReader::new(&path);

    let contents = reader.read(true).unwrap();
    assert_eq!(contents.graph.graph_ids().count(), 0);

    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn read_rejects_an_unknown_format_version() {
    let path = temp_path("future-format");
    fs::write(&path, b"(format_version:2)\n").unwrap();

    let err = SndFileReader::new(&path).read(true).unwrap_err();
    assert!(matches!(
        err,
        SndFileReadError::OpLog(crate::oplog::OpLogError::UnsupportedFormatVersion(2))
    ));

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(crate::lock_path_for(&path));
}

#[test]
fn read_bytes_reports_not_found_instead_of_defaulting() {
    let path = temp_path("bytes-missing");
    let reader = SndFileReader::new(&path);

    // Unlike `read`, `read_bytes` has no decoded `SndContents` to default
    // to, so a missing file is a real `NotFound`-kind IO error.
    match reader.read_bytes(true) {
        Err(SndFileReadError::Io(err)) => {
            assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
        },
        other => panic!("expected FileReadError::Io(NotFound), got {other:?}"),
    }

    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn read_bytes_returns_the_raw_written_bytes() {
    let path = temp_path("bytes-roundtrip");
    let writer = SndFileWriter::new(&path);
    let reader = SndFileReader::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();

    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "root"),
            },
            true,
        )
        .unwrap();

    let bytes = reader.read_bytes(true).unwrap();
    let contents = crate::oplog::read_snd_contents_from_bytes(&bytes).unwrap();
    let state = contents.graph.current_revision_state(graph).unwrap();
    assert!(state.nodes.contains_key(&node));

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn read_round_trips_what_a_writer_wrote() {
    let path = temp_path("roundtrip");
    let writer = SndFileWriter::new(&path);
    let reader = SndFileReader::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();

    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "root"),
            },
            true,
        )
        .unwrap();

    let contents = reader.read(true).unwrap();
    let state = contents.graph.current_revision_state(graph).unwrap();
    assert!(state.nodes.contains_key(&node));

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn read_releases_the_lock_before_returning() {
    let path = temp_path("release");
    let reader = SndFileReader::new(&path);

    reader.read(true).unwrap();

    // If `read` actually released its shared lock before returning, an
    // exclusive lock (what a writer takes) must be immediately
    // available right afterward -- nothing else is holding anything.
    let check = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&reader.lock_path)
        .unwrap();
    FileExt::try_lock(&check).expect("lock should be free after read() returns");
    FileExt::unlock(&check).unwrap();

    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn concurrent_shared_locks_do_not_block_each_other() {
    let path = temp_path("shared");
    let reader = SndFileReader::new(&path);
    fs::create_dir_all(reader.parent_dir()).unwrap();

    let first = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&reader.lock_path)
        .unwrap();
    FileExt::lock_shared(&first).unwrap();

    // A second, independent shared lock on the same file must succeed
    // immediately while the first is still held.
    let second = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&reader.lock_path)
        .unwrap();
    FileExt::try_lock_shared(&second).expect("shared locks must not exclude each other");

    // But an exclusive lock (what a writer needs) must not be available
    // while either shared lock is still held.
    let exclusive = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&reader.lock_path)
        .unwrap();
    assert!(matches!(
        FileExt::try_lock(&exclusive),
        Err(fs4::TryLockError::WouldBlock)
    ));

    FileExt::unlock(&first).unwrap();
    FileExt::unlock(&second).unwrap();

    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn non_blocking_read_fails_fast_when_write_locked() {
    let path = temp_path("nonblocking");
    let reader = SndFileReader::new(&path);
    fs::create_dir_all(reader.parent_dir()).unwrap();

    let held_lock = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&reader.lock_path)
        .unwrap();
    FileExt::lock(&held_lock).unwrap();

    match reader.read(false) {
        Err(SndFileReadError::Locked) => {},
        Err(other) => panic!("expected FileReadError::Locked, got {other:?}"),
        Ok(_) => panic!("expected FileReadError::Locked, got Ok"),
    }

    FileExt::unlock(&held_lock).unwrap();
    drop(held_lock);

    reader.read(false).unwrap();

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&reader.lock_path);
}

#[test]
fn many_concurrent_readers_all_succeed() {
    let path = temp_path("many-readers");
    let writer = SndFileWriter::new(&path);
    let graph = GraphId::new_v4();
    let node = GraphNodeId::new_v4();
    writer
        .write(
            SndFileEdit::Graph {
                graph,
                checksum: 0,
                operations: add_node_ops(node, "root"),
            },
            true,
        )
        .unwrap();

    let reader = Arc::new(SndFileReader::new(&path));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let reader = reader.clone();
            std::thread::spawn(move || reader.read(true).unwrap())
        })
        .collect();

    for handle in handles {
        let contents = handle.join().unwrap();
        let state = contents.graph.current_revision_state(graph).unwrap();
        assert!(state.nodes.contains_key(&node));
    }

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&reader.lock_path);
}
