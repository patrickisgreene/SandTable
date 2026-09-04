use pretty_assertions_sorted::assert_eq_sorted as assert_eq;

use super::*;
use crate::RawValue;

#[test]
fn graph_ids_lists_registered_graphs() {
    let (db, graph) = db_with_graph();
    assert_eq!(db.graph_ids().collect::<Vec<_>>(), vec![graph]);
}

#[test]
fn revisions_can_be_queried_by_id() {
    let (mut db, graph) = db_with_graph();
    let r1 = seed_revision(&mut db, graph, vec![add_node(node_id(), 1)]);
    let r2 = seed_revision(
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

    assert_eq!(db.current_revision_id(graph), Ok(r2));
    assert_eq!(db.current_revision(graph).unwrap().id, r2);
    assert_eq!(db.revision(graph, r1).unwrap().id, r1);
    assert_eq!(
        db.revision_ids(graph).unwrap().collect::<Vec<_>>(),
        vec![r1, r2]
    );
    assert_eq!(db.revisions(graph).unwrap().count(), 2);
}

#[test]
fn empty_graph_has_no_revisions() {
    let (db, graph) = db_with_graph();
    assert_eq!(db.revision_ids(graph).unwrap().count(), 0);
    assert!(db.current_revision(graph).is_err());
    assert!(db.current_revision_id(graph).is_err());
}

#[test]
fn unknown_graph_is_rejected() {
    let (db, _) = db_with_graph();
    let missing = graph_id();
    assert!(db.revision_ids(missing).is_err());
    assert!(db.revisions(missing).is_err());
    assert_eq!(
        db.current_revision(missing).unwrap_err(),
        GraphError::InvalidGraphId(missing)
    );
    assert_eq!(
        db.current_revision_id(missing).unwrap_err(),
        GraphError::InvalidGraphId(missing)
    );
    assert_eq!(
        db.revision(missing, revision_id()).unwrap_err(),
        GraphError::InvalidGraphId(missing)
    );
}

#[test]
fn unknown_revision_is_rejected() {
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![]);
    let missing = revision_id();
    assert_eq!(
        db.revision(graph, missing),
        Err(GraphError::InvalidRevisionId(missing))
    );
}

#[test]
fn attribute_returns_none_for_missing_key() {
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![]);
    assert_eq!(db.attribute(graph, "nope"), None);
}

#[test]
fn attribute_returns_the_most_recent_update() {
    let (mut db, graph) = db_with_graph();
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        )],
    );
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"blue".to_vec(),
            },
        )],
    );
    assert_eq!(
        db.attribute(graph, "color"),
        Some(&RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        })
    );
}

#[test]
fn max_revision_count_uses_default_when_unset() {
    let (db, graph) = db_with_graph();
    assert_eq!(
        db.max_revision_count(graph),
        DEFAULT_MAX_REVISION_COUNT as usize
    );
}

#[test]
fn max_revision_count_reads_stored_attribute() {
    let (mut db, graph) = db_with_graph();
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "max_revision_count",
            RawValue {
                type_path: "u32".into(),
                bytes:     3u32.to_le_bytes().to_vec(),
            },
        )],
    );
    assert_eq!(db.max_revision_count(graph), 3);
}

#[test]
fn checksum_functions_are_callable() {
    let (db, _) = db_with_graph();
    let _: u64 = db.checksum();
    let _: u64 = db.calculate_checksum();
    let _: u64 = ops(vec![add_node(node_id(), 1)]).checksum();
}

#[test]
fn revision_state_accumulates_through_the_target_revision() {
    let a = node_id();
    let (mut db, graph) = db_with_graph();
    let r1 = seed_revision(&mut db, graph, vec![add_node(a, 1)]);
    let r2 = seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )],
    );

    let mut at_r1 = GraphState::default();
    at_r1.apply(&ops(vec![add_node(a, 1)])).unwrap();
    assert_eq!(db.revision_state(graph, r1).unwrap(), at_r1);

    let mut at_r2 = GraphState::default();
    at_r2
        .apply(&ops(vec![
            add_node(a, 1),
            update_attr(
                "x",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     2u32.to_le_bytes().to_vec(),
                },
            ),
        ]))
        .unwrap();
    assert_eq!(db.revision_state(graph, r2).unwrap(), at_r2);
}

#[test]
fn current_revision_state_applies_all_revisions() {
    let a = node_id();
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![add_node(a, 1)]);
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )],
    );

    let state = db.current_revision_state(graph).unwrap();
    assert_eq!(state.nodes.get(&a), Some(&1));
    assert_eq!(
        state.attributes.get("x"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn revise_accepts_a_valid_revision() {
    let a = node_id();
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![add_node(a, 1)]);
    let before = db.checksum();

    let id = db
        .revise(
            graph,
            before,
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

#[test]
fn revise_rejects_operations_on_missing_nodes() {
    let a = node_id();
    let missing = node_id();
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![add_node(a, 1)]);

    let err = db
        .revise(graph, 0, ops(vec![remove_node(missing)]))
        .unwrap_err();
    assert_eq!(err, vec![GraphError::InvalidNodeId(missing)]);
}

#[test]
fn revise_accepts_adding_and_linking_a_node_in_the_same_batch() {
    let existing = node_id();
    let new = node_id();
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![add_node(existing, 1)]);
    let before = db.checksum();

    let id = db
        .revise(
            graph,
            before,
            ops(vec![add_node(new, 2), link(new, existing)]),
        )
        .unwrap();

    assert_eq!(db.current_revision_id(graph).unwrap(), id);
}

#[test]
fn revise_rejects_linking_a_node_removed_earlier_in_the_same_batch() {
    let a = node_id();
    let b = node_id();
    let (mut db, graph) = db_with_graph();
    seed_revision(&mut db, graph, vec![add_node(a, 1), add_node(b, 2)]);
    let before = db.checksum();

    let err = db
        .revise(graph, before, ops(vec![remove_node(a), link(a, b)]))
        .unwrap_err();
    assert_eq!(err, vec![GraphError::InvalidNodeId(a)]);
}

#[test]
fn revise_compacts_beyond_max_revision_count() {
    let (mut db, graph) = db_with_graph();
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "max_revision_count",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )],
    );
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
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )],
    );
    seed_revision(
        &mut db,
        graph,
        vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     3u32.to_le_bytes().to_vec(),
            },
        )],
    );

    db.revise(graph, 0, ops(vec![])).unwrap();

    assert_eq!(db.revisions(graph).unwrap().count(), 2);
    let state = db.current_revision_state(graph).unwrap();
    assert_eq!(
        state.attributes.get("x"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     3u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn revisions_since_the_current_checksum_is_empty() {
    // Unlike `seed_revision` (which only stamps the pushed revision's
    // `checksum_after`, not the database's own cached checksum), `revise`
    // keeps both in sync -- exactly what `revisions_since` needs to find a
    // real boundary match.
    let (mut db, graph) = db_with_graph();
    db.revise(
        graph,
        0,
        ops(vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    assert_eq!(
        db.revisions_since(graph, db.checksum()).unwrap(),
        empty_ops()
    );
}

#[test]
fn revisions_since_returns_everything_added_after_a_checksum() {
    let (mut db, graph) = db_with_graph();
    db.revise(
        graph,
        0,
        ops(vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    let before_r2 = db.checksum();
    db.revise(
        graph,
        before_r2,
        ops(vec![update_attr(
            "y",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    assert_eq!(
        db.revisions_since(graph, before_r2).unwrap(),
        ops(vec![update_attr(
            "y",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            }
        )])
    );
}

#[test]
fn revisions_since_an_unknown_checksum_returns_full_history() {
    let (mut db, graph) = db_with_graph();
    db.revise(
        graph,
        0,
        ops(vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    let before_r2 = db.checksum();
    db.revise(
        graph,
        before_r2,
        ops(vec![update_attr(
            "y",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    assert_eq!(
        db.revisions_since(graph, 0).unwrap(),
        ops(vec![
            update_attr(
                "x",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                }
            ),
            update_attr(
                "y",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     2u32.to_le_bytes().to_vec(),
                }
            ),
        ])
    );
}

#[test]
fn revisions_since_rejects_unknown_graph() {
    let (db, _) = db_with_graph();
    let missing = graph_id();
    assert_eq!(
        db.revisions_since(missing, 0).unwrap_err(),
        GraphError::InvalidGraphId(missing)
    );
}

#[test]
fn amend_folds_edits_into_the_open_revision() {
    let a = node_id();
    let (mut db, graph) = db_with_graph();
    let working = db.revise(graph, 0, ops(vec![add_node(a, 1)])).unwrap();

    db.amend(
        graph,
        working,
        ops(vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    db.amend(
        graph,
        working,
        ops(vec![update_attr(
            "x",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    // Still one revision -- `amend` folds in place rather than appending.
    assert_eq!(db.revisions(graph).unwrap().count(), 1);
    assert_eq!(db.current_revision_id(graph).unwrap(), working);

    let state = db.current_revision_state(graph).unwrap();
    assert_eq!(state.nodes.get(&a), Some(&1));
    assert_eq!(
        state.attributes.get("x"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn amend_rejects_a_stale_revision_id() {
    let (mut db, graph) = db_with_graph();
    db.revise(graph, 0, ops(vec![])).unwrap();
    let stale = revision_id();

    let err = db.amend(graph, stale, ops(vec![])).unwrap_err();
    assert_eq!(err, vec![GraphError::InvalidRevisionId(stale)]);
}

#[test]
fn amend_rejects_operations_on_missing_nodes() {
    let missing = node_id();
    let (mut db, graph) = db_with_graph();
    let working = db.revise(graph, 0, ops(vec![])).unwrap();

    let err = db
        .amend(graph, working, ops(vec![remove_node(missing)]))
        .unwrap_err();
    assert_eq!(err, vec![GraphError::InvalidNodeId(missing)]);
}
