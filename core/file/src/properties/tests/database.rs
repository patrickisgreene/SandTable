use pretty_assertions_sorted::assert_eq_sorted as assert_eq;

use super::*;
use crate::RawValue;

#[test]
fn apply_with_current_checksum_applies_operations() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    assert_eq!(
        db.entry(&"a".to_string()),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn apply_with_stale_checksum_allows_non_conflicting_operations() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    db.apply(
        checksum,
        ops(vec![insert(
            "b",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    assert_eq!(
        db.entry(&"b".to_string()),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn apply_rejects_divergent_insert_on_stale_checksum() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    let err = db
        .apply(
            checksum,
            ops(vec![insert(
                "a",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     2u32.to_le_bytes().to_vec(),
                },
            )]),
        )
        .unwrap_err();
    assert_eq!(
        err,
        vec![PropertiesError::Conflict(vec![
            PropertiesConflict::EntryModified(
                "a".to_string(),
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
fn apply_rejects_remove_of_remotely_reinserted_key() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    let err = db.apply(checksum, ops(vec![remove("a")])).unwrap_err();
    assert_eq!(
        err,
        vec![PropertiesError::Conflict(vec![
            PropertiesConflict::EntryRemoved(
                "a".to_string(),
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                }
            )
        ])]
    );
}

#[test]
fn apply_rejects_divergent_attribute_on_stale_checksum() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        )]),
    )
    .unwrap();

    let err = db
        .apply(
            checksum,
            ops(vec![insert(
                "color",
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"blue".to_vec(),
                },
            )]),
        )
        .unwrap_err();
    assert_eq!(
        err,
        vec![PropertiesError::Conflict(vec![
            PropertiesConflict::EntryModified(
                "color".into(),
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"blue".to_vec(),
                },
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"red".to_vec(),
                }
            )
        ])]
    );
}

#[test]
fn apply_with_stale_checksum_accepts_idempotent_writes() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    assert_eq!(
        db.entry(&"a".to_string()),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn apply_changes_the_checksum_when_state_changes() {
    let mut db = db();
    let before = db.checksum();
    db.apply(
        before,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();
    assert_ne!(db.checksum(), before);
}

#[test]
fn entry_returns_none_for_missing_key() {
    let db = db();
    assert_eq!(db.entry(&"nope".to_string()), None);
}

#[test]
fn state_accessors_expose_entries_and_attributes() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]),
    )
    .unwrap();

    assert_eq!(
        db.entries().get("a"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        })
    );
    assert_eq!(
        db.state().entries.get("a"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn checksum_functions_are_callable() {
    let db = db();
    let _: u64 = db.checksum();
    let _: u64 = db.calculate_checksum();
    let _: u64 = ops(vec![insert(
        "a",
        RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        },
    )])
    .checksum();
}
