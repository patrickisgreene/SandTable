use pretty_assertions_sorted::assert_eq;

use super::*;

#[test]
fn attribute_returns_the_update_value() {
    let o = ops(vec![update_attr(
        "foo",
        RawValue {
            type_path: "u32".into(),
            bytes:     3u32.to_le_bytes().to_vec(),
        },
    )]);
    assert_eq!(
        o.attribute("foo"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     3u32.to_le_bytes().to_vec(),
        })
    );
    assert_eq!(o.attribute("bar"), None);
}

#[test]
fn merge_removes_superseded_attribute_updates() {
    let mut newer = ops(vec![delete_attr("foo")]);
    ops(vec![update_attr(
        "foo",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(newer, ops(vec![delete_attr("foo")]));
}

#[test]
fn merge_update_supersedes_prior_update_and_delete() {
    let mut newer = ops(vec![update_attr(
        "foo",
        RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        },
    )]);
    ops(vec![
        update_attr(
            "foo",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
        delete_attr("foo"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(
        newer,
        ops(vec![update_attr(
            "foo",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            }
        )])
    );
}

#[test]
fn merge_removes_superseded_node_meta_updates() {
    let a = node_id();
    let mut newer = ops(vec![delete_meta(a, "color")]);
    ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(newer, ops(vec![delete_meta(a, "color")]));
}

#[test]
fn merge_node_meta_update_supersedes_prior_update_and_delete() {
    let a = node_id();
    let mut newer = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        },
    )]);
    ops(vec![
        update_meta(
            a,
            "color",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
        delete_meta(a, "color"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(
        newer,
        ops(vec![update_meta(
            a,
            "color",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            }
        )])
    );
}

#[test]
fn merge_node_meta_keeps_edits_to_unrelated_keys_and_nodes() {
    let a = node_id();
    let b = node_id();
    let mut newer = ops(vec![update_meta(
        a,
        "color",
        RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        },
    )]);
    ops(vec![
        update_meta(
            a,
            "size",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
        update_meta(
            b,
            "color",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(
        newer,
        ops(vec![
            update_meta(
                a,
                "size",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                }
            ),
            update_meta(
                b,
                "color",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                }
            ),
            update_meta(
                a,
                "color",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     2u32.to_le_bytes().to_vec(),
                }
            ),
        ])
    );
}

#[test]
fn merge_remove_supersedes_prior_node_meta_edits_for_the_node() {
    let a = node_id();
    let mut newer = ops(vec![remove_node(a)]);
    ops(vec![
        add_node(a, 1),
        update_meta(
            a,
            "color",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
        delete_meta(a, "size"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(newer, ops(vec![remove_node(a)]));
}

#[test]
fn merge_remove_supersedes_prior_ops_for_the_node() {
    let a = node_id();
    let b = node_id();
    let mut newer = ops(vec![remove_node(a)]);
    ops(vec![add_node(a, 1), link(a, b), unlink(a, b)])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![remove_node(a)]));
}

#[test]
fn merge_unlink_supersedes_prior_link_between_the_nodes() {
    let a = node_id();
    let b = node_id();
    let mut newer = ops(vec![unlink(a, b)]);
    ops(vec![link(a, b)]).merge_into_self(&mut newer).unwrap();
    assert_eq!(newer, ops(vec![unlink(a, b)]));
}

#[test]
fn merge_unlink_keeps_links_to_unrelated_nodes() {
    let a = node_id();
    let b = node_id();
    let c = node_id();
    let mut newer = ops(vec![unlink(a, b)]);
    ops(vec![link(a, c)]).merge_into_self(&mut newer).unwrap();
    assert_eq!(newer, ops(vec![link(a, c), unlink(a, b)]));
}

#[test]
fn merge_preserves_the_resulting_state() {
    let a = node_id();
    let b = node_id();
    let older = ops(vec![
        update_attr(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        ),
        add_node(a, 1),
        add_node(b, 2),
        update_attr(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"green".to_vec(),
            },
        ),
        update_meta(
            a,
            "label",
            RawValue {
                type_path: "String".into(),
                bytes:     b"a".to_vec(),
            },
        ),
        update_meta(
            b,
            "label",
            RawValue {
                type_path: "String".into(),
                bytes:     b"b".to_vec(),
            },
        ),
    ]);
    let mut newer = ops(vec![
        delete_attr("color"),
        remove_node(a),
        update_attr(
            "count",
            RawValue {
                type_path: "u32".into(),
                bytes:     7u32.to_le_bytes().to_vec(),
            },
        ),
        delete_meta(b, "label"),
    ]);

    let mut reference = GraphState::default();
    reference.apply(&older).unwrap();
    reference.apply(&newer).unwrap();

    older.merge_into_self(&mut newer).unwrap();
    let mut merged = GraphState::default();
    merged.apply(&newer).unwrap();

    assert_eq!(merged, reference);
}

#[test]
fn merge_preserves_operation_order() {
    let a = node_id();
    let older = ops(vec![add_node(a, 1), remove_node(a)]);
    let mut newer = ops(vec![add_node(a, 2)]);

    let mut reference = GraphState::default();
    reference.apply(&older).unwrap();
    reference.apply(&newer).unwrap();

    older.merge_into_self(&mut newer).unwrap();
    let mut merged = GraphState::default();
    merged.apply(&newer).unwrap();

    assert_eq!(merged, reference);
}
