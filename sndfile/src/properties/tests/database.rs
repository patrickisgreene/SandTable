use pretty_assertions_sorted::assert_eq_sorted as assert_eq;

use super::*;
use crate::SndData;

#[test]
fn apply_with_current_checksum_applies_operations() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();
    assert_eq!(db.entry(&"a".to_string()), Some(&SndData::Uint(1)));
}

#[test]
fn apply_with_stale_checksum_allows_non_conflicting_operations() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();

    db.apply(checksum, ops(vec![insert("b", SndData::Uint(2))]))
        .unwrap();
    assert_eq!(db.entry(&"b".to_string()), Some(&SndData::Uint(2)));
}

#[test]
fn apply_rejects_divergent_insert_on_stale_checksum() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();

    let err = db
        .apply(checksum, ops(vec![insert("a", SndData::Uint(2))]))
        .unwrap_err();
    assert_eq!(
        err,
        vec![PropertiesError::Conflict(vec![
            PropertiesConflict::EntryModified("a".to_string(), SndData::Uint(2), SndData::Uint(1))
        ])]
    );
}

#[test]
fn apply_rejects_remove_of_remotely_reinserted_key() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();

    let err = db.apply(checksum, ops(vec![remove("a")])).unwrap_err();
    assert_eq!(
        err,
        vec![PropertiesError::Conflict(vec![
            PropertiesConflict::EntryRemoved("a".to_string(), SndData::Uint(1))
        ])]
    );
}

#[test]
fn apply_rejects_divergent_attribute_on_stale_checksum() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(
        checksum,
        ops(vec![insert("color", SndData::String("red".to_string()))]),
    )
    .unwrap();

    let err = db
        .apply(
            checksum,
            ops(vec![insert("color", SndData::String("blue".to_string()))]),
        )
        .unwrap_err();
    assert_eq!(
        err,
        vec![PropertiesError::Conflict(vec![
            PropertiesConflict::EntryModified(
                "color".into(),
                SndData::String("blue".to_string()),
                SndData::String("red".to_string())
            )
        ])]
    );
}

#[test]
fn apply_with_stale_checksum_accepts_idempotent_writes() {
    let mut db = db();
    let checksum = db.checksum();
    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();

    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();
    assert_eq!(db.entry(&"a".to_string()), Some(&SndData::Uint(1)));
}

#[test]
fn apply_changes_the_checksum_when_state_changes() {
    let mut db = db();
    let before = db.checksum();
    db.apply(before, ops(vec![insert("a", SndData::Uint(1))]))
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
    db.apply(checksum, ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();

    assert_eq!(db.entries().get("a"), Some(&SndData::Uint(1)));
    assert_eq!(db.state().entries.get("a"), Some(&SndData::Uint(1)));
}

#[test]
fn checksum_functions_are_callable() {
    let db = db();
    let _: u64 = db.checksum();
    let _: u64 = db.calculate_checksum();
    let _: u64 = ops(vec![insert("a", SndData::Uint(1))]).checksum();
}
