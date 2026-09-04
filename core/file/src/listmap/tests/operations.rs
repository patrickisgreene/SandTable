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
fn merge_removes_superseded_inserts() {
    let mut newer = ops(vec![remove(1, 1)]);
    ops(vec![insert(1, 1, 10)])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![remove(1, 1)]));
}

#[test]
fn merge_insert_supersedes_prior_insert_and_remove() {
    let mut newer = ops(vec![insert(1, 1, 20)]);
    ops(vec![insert(1, 1, 10), remove(1, 1)])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![insert(1, 1, 20)]));
}

#[test]
fn merge_leaves_older_inserts_under_a_different_entry_key_alone() {
    // A remove/insert for one entry key must not compact away an older
    // insert under a different entry key on the same map key — that would
    // silently drop unrelated data during revision compaction.
    let mut newer = ops(vec![remove(1, 2)]);
    ops(vec![insert(1, 1, 10)])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![insert(1, 1, 10), remove(1, 2)]));
}
