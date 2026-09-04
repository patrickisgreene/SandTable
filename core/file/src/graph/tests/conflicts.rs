use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::{GraphNodeId, RawValue};

type NodeData = usize;
type LinkData = u8;

fn ops(edits: Vec<GraphEdit<NodeData, LinkData>>) -> GraphEditOperations<NodeData, LinkData> {
    let mut operations = GraphEditOperations::default();
    operations.extend(edits);
    operations
}

fn graph_id() -> GraphId { GraphId::new_v4() }

fn node_id() -> GraphNodeId { GraphNodeId::new_v4() }

fn add_node(id: GraphNodeId, data: NodeData) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::AddGraphNode(id, data)
}

fn remove_node(id: GraphNodeId) -> GraphEdit<NodeData, LinkData> { GraphEdit::RemoveGraphNode(id) }

fn link(a: GraphNodeId, b: GraphNodeId, data: LinkData) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::LinkGraphNode(a, b, data)
}

fn unlink(a: GraphNodeId, b: GraphNodeId) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::UnlinkGraphNodes(a, b)
}

fn update_attr(key: &str, value: RawValue) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::UpdateAttribute(key.into(), value)
}

fn delete_attr(key: &str) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::DeleteAttribute(key.into())
}

fn update_meta(node: GraphNodeId, key: &str, value: RawValue) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::UpdateNodeMeta(node, key.into(), value)
}

fn delete_meta(node: GraphNodeId, key: &str) -> GraphEdit<NodeData, LinkData> {
    GraphEdit::DeleteNodeMeta(node, key.into())
}

fn db_with_graph() -> (GraphDatabase<NodeData, LinkData>, GraphId) {
    let mut db = GraphDatabase::default();
    let graph = graph_id();
    db.insert(graph, vec![]);
    (db, graph)
}

fn seed_revision(
    db: &mut GraphDatabase<NodeData, LinkData>,
    graph: GraphId,
    edits: Vec<GraphEdit<NodeData, LinkData>>,
) -> GraphRevisionId {
    let id = GraphRevisionId::new_v4();
    let mut modifications = GraphEditOperations::default();
    modifications.extend(edits);
    {
        let revisions = db.graph_revisions_mut(graph).unwrap();
        revisions.push(GraphRevision {
            id,
            datetime: chrono::Utc::now(),
            modifications,
            checksum_after: 0,
        });
    }
    let checksum = db.calculate_checksum();
    db.graph_revisions_mut(graph)
        .unwrap()
        .last_mut()
        .unwrap()
        .checksum_after = checksum;
    id
}

#[test]
fn equal_attribute_updates_do_not_conflict() {
    let local = ops(vec![update_attr(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![update_attr(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_attribute_updates_conflict() {
    let local = ops(vec![update_attr(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![update_attr(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        },
    )]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![GraphConflict::AttributeModified(
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
            RawValue {
                type_path: "String".into(),
                bytes:     b"blue".to_vec(),
            }
        )]
    );
}

#[test]
fn update_against_delete_conflicts_in_both_directions() {
    let update = ops(vec![update_attr(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let delete = ops(vec![delete_attr("color")]);
    assert_eq!(
        update.conflicts_with(&delete),
        vec![GraphConflict::AttributeDeleted(
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            }
        )]
    );
    assert_eq!(
        delete.conflicts_with(&update),
        vec![GraphConflict::AttributeDeleted(
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            }
        )]
    );
}

#[test]
fn delete_against_delete_does_not_conflict() {
    let local = ops(vec![delete_attr("color")]);
    let remote = ops(vec![delete_attr("color")]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn equal_node_meta_updates_do_not_conflict() {
    let a = node_id();
    let local = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_node_meta_updates_conflict() {
    let a = node_id();
    let local = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        },
    )]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![GraphConflict::NodeMetaModified(
            a,
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
            RawValue {
                type_path: "String".into(),
                bytes:     b"blue".to_vec(),
            }
        )]
    );
}

#[test]
fn node_meta_update_against_delete_conflicts_in_both_directions() {
    let a = node_id();
    let update = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let delete = ops(vec![delete_meta(a, "color")]);
    assert_eq!(
        update.conflicts_with(&delete),
        vec![GraphConflict::NodeMetaDeleted(
            a,
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            }
        )]
    );
    assert_eq!(
        delete.conflicts_with(&update),
        vec![GraphConflict::NodeMetaDeleted(
            a,
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            }
        )]
    );
}

#[test]
fn node_meta_delete_against_delete_does_not_conflict() {
    let a = node_id();
    let local = ops(vec![delete_meta(a, "color")]);
    let remote = ops(vec![delete_meta(a, "color")]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn node_meta_conflicts_are_scoped_per_node() {
    let a = node_id();
    let b = node_id();
    let local = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![update_meta(
        b,
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        },
    )]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_node_additions_conflict() {
    let a = node_id();
    let local = ops(vec![add_node(a, 1)]);
    let remote = ops(vec![add_node(a, 2)]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![GraphConflict::NodeModified(a, 1, 2)]
    );
}

#[test]
fn equal_node_additions_do_not_conflict() {
    let a = node_id();
    let local = ops(vec![add_node(a, 1)]);
    let remote = ops(vec![add_node(a, 1)]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn add_against_remove_conflicts_in_both_directions() {
    let a = node_id();
    let add = ops(vec![add_node(a, 1)]);
    let remove = ops(vec![remove_node(a)]);
    assert_eq!(
        add.conflicts_with(&remove),
        vec![GraphConflict::NodeRemoved(a, 1)]
    );
    assert_eq!(
        remove.conflicts_with(&add),
        vec![GraphConflict::NodeRemoved(a, 1)]
    );
}

#[test]
fn remove_against_remove_does_not_conflict() {
    let a = node_id();
    let local = ops(vec![remove_node(a)]);
    let remote = ops(vec![remove_node(a)]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_links_of_the_same_pair_conflict() {
    let a = node_id();
    let b = node_id();
    let local = ops(vec![link(a, b, 1)]);
    let remote = ops(vec![link(a, b, 2)]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![GraphConflict::LinkModified(a, b, 1, 2)]
    );
}

#[test]
fn link_pairs_are_unordered_for_conflicts() {
    let a = node_id();
    let b = node_id();
    let local = ops(vec![link(a, b, 1)]);
    let remote = ops(vec![link(b, a, 2)]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![GraphConflict::LinkModified(a, b, 1, 2)]
    );
}

#[test]
fn link_against_unlink_conflicts_in_both_directions() {
    let a = node_id();
    let b = node_id();
    let link_op = ops(vec![link(a, b, 1)]);
    let unlink_op = ops(vec![unlink(a, b)]);
    assert_eq!(
        link_op.conflicts_with(&unlink_op),
        vec![GraphConflict::LinkRemoved(a, b, 1)]
    );
    assert_eq!(
        unlink_op.conflicts_with(&link_op),
        vec![GraphConflict::LinkRemoved(a, b, 1)]
    );
}

#[test]
fn link_against_removed_node_conflicts_in_both_directions() {
    let a = node_id();
    let b = node_id();
    let linked = ops(vec![link(a, b, 1)]);
    let removed = ops(vec![remove_node(a)]);
    assert_eq!(
        linked.conflicts_with(&removed),
        vec![GraphConflict::NodeMissing(a)]
    );
    assert_eq!(
        removed.conflicts_with(&linked),
        vec![GraphConflict::NodeMissing(a)]
    );
}

#[test]
fn unrelated_operations_do_not_conflict() {
    let a = node_id();
    let b = node_id();
    let c = node_id();
    let local = ops(vec![
        update_attr(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        ),
        add_node(a, 1),
        link(a, b, 1),
    ]);
    let remote = ops(vec![
        update_attr(
            "size",
            RawValue {
                type_path: "u32".into(),
                bytes:     3u32.to_le_bytes().to_vec(),
            },
        ),
        add_node(c, 2),
        link(b, c, 7),
    ]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn revise_rejects_conflicting_operations() {
    let (mut db, graph) = db_with_graph();
    let a = node_id();
    seed_revision(&mut db, graph, vec![add_node(a, 1)]);
    let base = db.calculate_checksum();
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )],
    );

    let err = db
        .revise(
            graph,
            base,
            ops(vec![update_attr(
                "x",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     2u32.to_le_bytes().to_vec(),
                },
            )]),
        )
        .unwrap_err();
    assert_eq!(
        err,
        vec![GraphError::Conflict(vec![
            GraphConflict::AttributeModified(
                "x".into(),
                RawValue {
                    type_path: "u32".into(),
                    bytes:     2u32.to_le_bytes().to_vec(),
                },
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                }
            )
        ])]
    );
}

#[test]
fn revise_scopes_conflicts_to_revisions_added_after_the_base() {
    let (mut db, graph) = db_with_graph();
    let a = node_id();
    // The caller has already seen this revision.
    seed_revision(&mut db, graph, vec![add_node(a, 1)]);
    let base = db.calculate_checksum();
    // A concurrent revision changes an unrelated attribute.
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )],
    );

    // Removing `a` conflicts with the base revision's add, but not with the
    // new revision, so the submit must be accepted.
    let id = db.revise(graph, base, ops(vec![remove_node(a)])).unwrap();
    assert_eq!(db.current_revision_id(graph).unwrap(), id);
}

#[test]
fn revise_accepts_operations_when_the_database_is_current() {
    let (mut db, graph) = db_with_graph();
    let a = node_id();
    seed_revision(&mut db, graph, vec![add_node(a, 1)]);
    let base = db.calculate_checksum();

    let id = db
        .revise(
            graph,
            base,
            ops(vec![update_attr(
                "x",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                },
            )]),
        )
        .unwrap();
    assert_eq!(db.current_revision_id(graph).unwrap(), id);
}
