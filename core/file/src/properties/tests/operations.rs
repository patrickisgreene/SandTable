use pretty_assertions_sorted::assert_eq;

use super::*;

#[test]
fn merge_update_supersedes_prior_update_and_delete() {
    let mut newer = ops(vec![insert(
        "foo",
        RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        },
    )]);
    ops(vec![
        insert(
            "foo",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
        remove("foo"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(
        newer,
        ops(vec![insert(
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
    let mut newer = ops(vec![remove("a")]);
    ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(newer, ops(vec![remove("a")]));
}

#[test]
fn merge_insert_supersedes_prior_insert_and_remove() {
    let mut newer = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        },
    )]);
    ops(vec![
        insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        ),
        remove("a"),
    ])
    .merge_into_self(&mut newer)
    .unwrap();
    assert_eq!(
        newer,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            }
        )])
    );
}
