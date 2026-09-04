use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::RawValue;

#[test]
fn equal_inserts_do_not_conflict() {
    let local = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )]);
    let remote = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_inserts_conflict() {
    let local = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )]);
    let remote = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        },
    )]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![PropertiesConflict::EntryModified(
            "a".to_string(),
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            }
        )]
    );
}

#[test]
fn insert_against_remove_conflicts_in_both_directions() {
    let insert = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )]);
    let remove = ops(vec![remove("a")]);
    assert_eq!(
        insert.conflicts_with(&remove),
        vec![PropertiesConflict::EntryRemoved(
            "a".to_string(),
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            }
        )]
    );
    assert_eq!(
        remove.conflicts_with(&insert),
        vec![PropertiesConflict::EntryRemoved(
            "a".to_string(),
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            }
        )]
    );
}

#[test]
fn remove_against_remove_does_not_conflict() {
    let local = ops(vec![remove("a")]);
    let remote = ops(vec![remove("a")]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn equal_entry_updates_do_not_conflict() {
    let local = ops(vec![insert(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![insert(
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
    let local = ops(vec![insert(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let remote = ops(vec![insert(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        },
    )]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![PropertiesConflict::EntryModified(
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
    let update = ops(vec![insert(
        "color",
        RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        },
    )]);
    let delete = ops(vec![remove("color")]);
    assert_eq!(
        update.conflicts_with(&delete),
        vec![PropertiesConflict::EntryRemoved(
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            }
        )]
    );
    assert_eq!(
        delete.conflicts_with(&update),
        vec![PropertiesConflict::EntryRemoved(
            "color".into(),
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        )]
    );
}

#[test]
fn delete_against_delete_does_not_conflict() {
    let local = ops(vec![remove("color")]);
    let remote = ops(vec![remove("color")]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}
