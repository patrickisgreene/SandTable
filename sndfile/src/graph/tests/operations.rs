use pretty_assertions_sorted::assert_eq;

use super::*;

#[test]
fn attribute_returns_the_update_value() {
    let o = ops(vec![update_attr("foo", SndData::Uint(3))]);
    assert_eq!(o.attribute("foo"), Some(&SndData::Uint(3)));
    assert_eq!(o.attribute("bar"), None);
}

#[test]
fn merge_removes_superseded_attribute_updates() {
    let mut newer = ops(vec![delete_attr("foo")]);
    ops(vec![update_attr("foo", SndData::Uint(1))])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![delete_attr("foo")]));
}

#[test]
fn merge_update_supersedes_prior_update_and_delete() {
    let mut newer = ops(vec![update_attr("foo", SndData::Uint(2))]);
    ops(vec![
        update_attr("foo", SndData::Uint(1)),
        delete_attr("foo"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(newer, ops(vec![update_attr("foo", SndData::Uint(2))]));
}

#[test]
fn merge_removes_superseded_node_meta_updates() {
    let a = node_id();
    let mut newer = ops(vec![delete_meta(a, "color")]);
    ops(vec![update_meta(a, "color", SndData::Uint(1))])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![delete_meta(a, "color")]));
}

#[test]
fn merge_node_meta_update_supersedes_prior_update_and_delete() {
    let a = node_id();
    let mut newer = ops(vec![update_meta(a, "color", SndData::Uint(2))]);
    ops(vec![
        update_meta(a, "color", SndData::Uint(1)),
        delete_meta(a, "color"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(newer, ops(vec![update_meta(a, "color", SndData::Uint(2))]));
}

#[test]
fn merge_node_meta_keeps_edits_to_unrelated_keys_and_nodes() {
    let a = node_id();
    let b = node_id();
    let mut newer = ops(vec![update_meta(a, "color", SndData::Uint(2))]);
    ops(vec![
        update_meta(a, "size", SndData::Uint(1)),
        update_meta(b, "color", SndData::Uint(1)),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(
        newer,
        ops(vec![
            update_meta(a, "size", SndData::Uint(1)),
            update_meta(b, "color", SndData::Uint(1)),
            update_meta(a, "color", SndData::Uint(2)),
        ])
    );
}

#[test]
fn merge_remove_supersedes_prior_node_meta_edits_for_the_node() {
    let a = node_id();
    let mut newer = ops(vec![remove_node(a)]);
    ops(vec![
        add_node(a, 1),
        update_meta(a, "color", SndData::Uint(1)),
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
        update_attr("color", SndData::String("red".to_string())),
        add_node(a, 1),
        add_node(b, 2),
        update_attr("color", SndData::String("green".to_string())),
        update_meta(a, "label", SndData::String("a".to_string())),
        update_meta(b, "label", SndData::String("b".to_string())),
    ]);
    let mut newer = ops(vec![
        delete_attr("color"),
        remove_node(a),
        update_attr("count", SndData::Uint(7)),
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
