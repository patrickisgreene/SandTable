use std::fs;

use bevy::asset::io::{AssetReader, Reader, file::FileAssetReader};
use uuid::Uuid;

use super::*;
use crate::{
    GraphNodeId, SndFileEdit, SndFileWriteError, SndFileWriter, SndNodeData,
    graph::{GraphEdit, GraphEditOperations, GraphId},
};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("snd-asset-test-{name}-{}", Uuid::new_v4()))
}

fn write_a_graph(path: &Path) {
    let writer = SndFileWriter::new(path);
    let mut ops = GraphEditOperations::new();
    ops.extend(vec![GraphEdit::AddGraphNode(
        GraphNodeId::new_v4(),
        SndNodeData::default(),
    )]);
    writer
        .write(
            SndFileEdit::Graph {
                graph:      GraphId::new_v4(),
                checksum:   0,
                operations: ops,
            },
            true,
        )
        .unwrap();
}

#[test]
fn read_snd_bytes_returns_the_written_bytes() {
    let path = temp_path("bytes");
    write_a_graph(&path);

    let reader = read_snd_bytes(path.clone(), Path::new("scene.sandtable")).unwrap();
    let contents: SndContents =
        bincode_next::serde::decode_from_slice(&reader.bytes, crate::SND_FORMAT)
            .unwrap()
            .0;
    assert_eq!(contents.graph.graph_ids().count(), 1);

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(crate::lock_path_for(&path));
}

#[test]
fn read_snd_bytes_reports_not_found_for_a_missing_file() {
    let path = temp_path("missing");

    match read_snd_bytes(path.clone(), Path::new("scene.sandtable")) {
        Err(err) => {
            assert_eq!(
                err,
                AssetReaderError::NotFound(PathBuf::from("scene.sandtable"))
            );
        },
        Ok(_) => panic!("expected AssetReaderError::NotFound, got Ok"),
    }

    let _ = fs::remove_file(crate::lock_path_for(&path));
}

#[test]
fn to_asset_reader_error_maps_locked_to_a_plain_io_error() {
    let err = to_asset_reader_error(SndFileReadError::Locked, Path::new("x.sandtable"));
    assert!(matches!(err, AssetReaderError::Io(_)));
}

#[test]
fn write_snd_bytes_round_trips_through_read_snd_bytes() {
    let path = temp_path("write-round-trip");

    let mut contents = SndContents::default();
    contents
        .graph
        .entry(GraphId::new_v4())
        .or_insert_with(Vec::new);
    let bytes = bincode_next::serde::encode_to_vec(&contents, crate::SND_FORMAT).unwrap();

    write_snd_bytes(path.clone(), &bytes).unwrap();

    let reader = read_snd_bytes(path.clone(), Path::new("scene.sandtable")).unwrap();
    let round_tripped: SndContents =
        bincode_next::serde::decode_from_slice(&reader.bytes, crate::SND_FORMAT)
            .unwrap()
            .0;
    assert_eq!(round_tripped.graph.graph_ids().count(), 1);

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(crate::lock_path_for(&path));
}

#[test]
fn write_snd_bytes_does_not_disturb_an_existing_graph_written_by_file_writer() {
    let path = temp_path("write-preserves-lock-coordination");
    write_a_graph(&path);

    let mut contents = SndContents::default();
    contents
        .graph
        .entry(GraphId::new_v4())
        .or_insert_with(Vec::new);
    contents
        .graph
        .entry(GraphId::new_v4())
        .or_insert_with(Vec::new);
    let bytes = bincode_next::serde::encode_to_vec(&contents, crate::SND_FORMAT).unwrap();
    write_snd_bytes(path.clone(), &bytes).unwrap();

    let on_disk = SndFileReader::new(&path).read(true).unwrap();
    assert_eq!(on_disk.graph.graph_ids().count(), 2);

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(crate::lock_path_for(&path));
}

#[test]
fn to_asset_saver_error_maps_locked_to_a_plain_io_error() {
    let err = to_asset_saver_error(SndFileWriteError::Locked);
    assert!(matches!(err, SndAssetLoaderError::Io(_)));
}

#[test]
fn non_sandtable_paths_fall_through_to_the_wrapped_reader() {
    let dir = temp_path("passthrough-dir");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plain.txt"), b"just bytes, no locking").unwrap();

    let reader = SndReader::<()> {
        inner:    Box::new(FileAssetReader::new(&dir)),
        root:     dir.clone(),
        _phantom: Default::default(),
    };
    let mut bytes = Vec::new();
    bevy::platform::future::block_on(async {
        let Ok(mut inner) = AssetReader::read(&reader, Path::new("plain.txt")).await else {
            panic!("expected the read to succeed");
        };
        inner.read_to_end(&mut bytes).await.unwrap();
    });
    assert_eq!(bytes, b"just bytes, no locking");

    let _ = fs::remove_dir_all(&dir);
}
