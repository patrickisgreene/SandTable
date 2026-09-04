use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::RawValue;

type Key = usize;
type Value = u8;

fn ops(edits: Vec<ListMapEdit<Key, Key, Value>>) -> ListMapEditOperations<Key, Key, Value> {
    let mut operations = ListMapEditOperations::default();
    operations.extend(edits);
    operations
}

fn insert(key: Key, key2: Key, value: Value) -> ListMapEdit<Key, Key, Value> {
    ListMapEdit::Insert(key, key2, value)
}

fn remove(key: Key, key2: Key) -> ListMapEdit<Key, Key, Value> { ListMapEdit::Remove(key, key2) }

fn update_attr(key: &str, value: RawValue) -> ListMapEdit<Key, Key, Value> {
    ListMapEdit::UpdateAttribute(key.into(), value)
}

fn delete_attr(key: &str) -> ListMapEdit<Key, Key, Value> {
    ListMapEdit::DeleteAttribute(key.into())
}

#[test]
fn equal_inserts_do_not_conflict() {
    let local = ops(vec![insert(1, 1, 10)]);
    let remote = ops(vec![insert(1, 1, 10)]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_inserts_conflict() {
    let local = ops(vec![insert(1, 1, 10)]);
    let remote = ops(vec![insert(1, 1, 20)]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![ListMapConflict::EntryModified(1, 1, 10, 20)]
    );
}

#[test]
fn insert_against_remove_conflicts_in_both_directions() {
    let insert = ops(vec![insert(1, 1, 10)]);
    let remove = ops(vec![remove(1, 1)]);
    assert_eq!(
        insert.conflicts_with(&remove),
        vec![ListMapConflict::EntryRemoved(1, 1, 10)]
    );
    assert_eq!(
        remove.conflicts_with(&insert),
        vec![ListMapConflict::EntryRemoved(1, 1, 10)]
    );
}

#[test]
fn inserts_under_the_same_map_key_but_different_entry_keys_do_not_conflict() {
    // The whole point of splitting entries out with their own key: a
    // divergent value under a different entry key is unrelated data, not a
    // conflict — unlike the old behavior where any two edits touching the
    // same map key collided regardless of which entry they actually changed.
    let local = ops(vec![insert(1, 1, 10)]);
    let remote = ops(vec![insert(1, 2, 20)]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn remove_under_one_entry_key_does_not_conflict_with_insert_under_another() {
    let insert = ops(vec![insert(1, 1, 10)]);
    let remove = ops(vec![remove(1, 2)]);
    assert_eq!(insert.conflicts_with(&remove), vec![]);
    assert_eq!(remove.conflicts_with(&insert), vec![]);
}

#[test]
fn remove_against_remove_does_not_conflict() {
    let local = ops(vec![remove(1, 1)]);
    let remote = ops(vec![remove(1, 1)]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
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
        vec![ListMapConflict::AttributeModified(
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
        vec![ListMapConflict::AttributeDeleted(
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            }
        )]
    );
    assert_eq!(
        delete.conflicts_with(&update),
        vec![ListMapConflict::AttributeDeleted(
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
