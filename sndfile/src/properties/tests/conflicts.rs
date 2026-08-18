use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::SndData;

#[test]
fn equal_inserts_do_not_conflict() {
    let local = ops(vec![insert("a", SndData::Uint(1))]);
    let remote = ops(vec![insert("a", SndData::Uint(1))]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_inserts_conflict() {
    let local = ops(vec![insert("a", SndData::Uint(1))]);
    let remote = ops(vec![insert("a", SndData::Uint(2))]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![PropertiesConflict::EntryModified(
            "a".to_string(),
            SndData::Uint(1),
            SndData::Uint(2)
        )]
    );
}

#[test]
fn insert_against_remove_conflicts_in_both_directions() {
    let insert = ops(vec![insert("a", SndData::Uint(1))]);
    let remove = ops(vec![remove("a")]);
    assert_eq!(
        insert.conflicts_with(&remove),
        vec![PropertiesConflict::EntryRemoved(
            "a".to_string(),
            SndData::Uint(1)
        )]
    );
    assert_eq!(
        remove.conflicts_with(&insert),
        vec![PropertiesConflict::EntryRemoved(
            "a".to_string(),
            SndData::Uint(1)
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
    let local = ops(vec![insert("color", SndData::String("red".to_string()))]);
    let remote = ops(vec![insert("color", SndData::String("red".to_string()))]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}

#[test]
fn divergent_attribute_updates_conflict() {
    let local = ops(vec![insert("color", SndData::String("red".to_string()))]);
    let remote = ops(vec![insert("color", SndData::String("blue".to_string()))]);
    assert_eq!(
        local.conflicts_with(&remote),
        vec![PropertiesConflict::EntryModified(
            "color".into(),
            SndData::String("red".to_string()),
            SndData::String("blue".to_string())
        )]
    );
}

#[test]
fn update_against_delete_conflicts_in_both_directions() {
    let update = ops(vec![insert("color", SndData::String("red".to_string()))]);
    let delete = ops(vec![remove("color")]);
    assert_eq!(
        update.conflicts_with(&delete),
        vec![PropertiesConflict::EntryRemoved(
            "color".into(),
            SndData::String("red".to_string())
        )]
    );
    assert_eq!(
        delete.conflicts_with(&update),
        vec![PropertiesConflict::EntryRemoved(
            "color".into(),
            SndData::String("red".to_string()),
        )]
    );
}

#[test]
fn delete_against_delete_does_not_conflict() {
    let local = ops(vec![remove("color")]);
    let remote = ops(vec![remove("color")]);
    assert_eq!(local.conflicts_with(&remote), vec![]);
}
