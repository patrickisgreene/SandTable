use pretty_assertions_sorted::assert_eq_sorted as assert_eq;

use super::*;
use crate::RawValue;

#[test]
fn map_ids_lists_registered_maps() {
    let (db, map) = db_with_map();
    assert_eq!(db.map_ids().collect::<Vec<_>>(), vec![map]);
}

#[test]
fn empty_map_has_no_revisions() {
    let (db, map) = db_with_map();
    assert_eq!(db.revision_ids(map).unwrap().count(), 0);
    assert!(db.current_revision(map).is_err());
    assert!(db.current_revision_id(map).is_err());
}

#[test]
fn unknown_map_is_rejected() {
    let (db, _) = db_with_map();
    let missing = map_id();
    assert!(db.revision_ids(missing).is_err());
    assert!(db.revisions(missing).is_err());
    assert_eq!(
        db.current_revision(missing).unwrap_err(),
        ListMapError::InvalidListMapId(missing)
    );
    assert_eq!(
        db.current_revision_id(missing).unwrap_err(),
        ListMapError::InvalidListMapId(missing)
    );
    assert_eq!(
        db.revision(missing, revision_id()).unwrap_err(),
        ListMapError::InvalidListMapId(missing)
    );
}

#[test]
fn unknown_revision_is_rejected() {
    let (mut db, map) = db_with_map();
    seed_revision(&mut db, map, vec![]);
    let missing = revision_id();
    assert_eq!(
        db.revision(map, missing),
        Err(ListMapError::InvalidRevisionId(missing))
    );
}

#[test]
fn attribute_returns_none_for_missing_key() {
    let (mut db, map) = db_with_map();
    seed_revision(&mut db, map, vec![]);
    assert_eq!(db.attribute(map, "nope"), None);
}

#[test]
fn attribute_returns_the_most_recent_update() {
    let (mut db, map) = db_with_map();
    seed_revision(
        &mut db,
        map,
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
        map,
        vec![update_attr(
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"blue".to_vec(),
            },
        )],
    );
    assert_eq!(
        db.attribute(map, "color"),
        Some(&RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        })
    );
}

#[test]
fn entry_returns_none_for_missing_key() {
    let (mut db, map) = db_with_map();
    seed_revision(&mut db, map, vec![]);
    assert_eq!(db.entry(map, &1, &1), None);
}

#[test]
fn entry_returns_the_most_recent_insert() {
    let (mut db, map) = db_with_map();
    seed_revision(&mut db, map, vec![insert(1, 1, 10)]);
    seed_revision(&mut db, map, vec![insert(1, 1, 20)]);
    assert_eq!(db.entry(map, &1, &1), Some(&20));
}

#[test]
fn entry_returns_none_after_remove() {
    let (mut db, map) = db_with_map();
    seed_revision(&mut db, map, vec![insert(1, 1, 10)]);
    seed_revision(&mut db, map, vec![remove(1, 1)]);
    assert_eq!(db.entry(map, &1, &1), None);
}

#[test]
fn entry_is_scoped_to_its_own_entry_key() {
    // Removing one entry key under a map key must not affect a sibling
    // entry key under the same map key.
    let (mut db, map) = db_with_map();
    seed_revision(&mut db, map, vec![insert(1, 1, 10), insert(1, 2, 20)]);
    seed_revision(&mut db, map, vec![remove(1, 1)]);
    assert_eq!(db.entry(map, &1, &1), None);
    assert_eq!(db.entry(map, &1, &2), Some(&20));
}

#[test]
fn max_revision_count_uses_default_when_unset() {
    let (db, map) = db_with_map();
    assert_eq!(
        db.max_revision_count(map),
        DEFAULT_MAX_REVISION_COUNT as usize
    );
}

#[test]
fn max_revision_count_reads_stored_attribute() {
    let (mut db, map) = db_with_map();
    seed_revision(
        &mut db,
        map,
        vec![update_attr(
            "max_revision_count",
            RawValue {
                type_path: "u32".into(),
                bytes:     3u32.to_le_bytes().to_vec(),
            },
        )],
    );
    assert_eq!(db.max_revision_count(map), 3);
}

#[test]
fn revise_compacts_beyond_max_revision_count() {
    let (mut db, map) = db_with_map();
    seed_revision(
        &mut db,
        map,
        vec![update_attr(
            "max_revision_count",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )],
    );
    seed_revision(&mut db, map, vec![insert(1, 1, 1)]);
    seed_revision(&mut db, map, vec![insert(1, 1, 2)]);
    seed_revision(&mut db, map, vec![insert(1, 1, 3)]);

    db.revise(map, 0, ops(vec![])).unwrap();

    assert_eq!(db.revisions(map).unwrap().count(), 2);
    let state = db.current_revision_state(map).unwrap();
    assert_eq!(state.entries.get(&1).map(|x| x.get(&1)).flatten(), Some(&3));
}

#[test]
fn revisions_since_the_current_checksum_is_empty() {
    // Unlike `seed_revision` (which only stamps the pushed revision's
    // `checksum_after`, not the database's own cached checksum), `revise`
    // keeps both in sync -- exactly what `revisions_since` needs to find a
    // real boundary match.
    let (mut db, map) = db_with_map();
    db.revise(map, 0, ops(vec![insert(1, 1, 1)])).unwrap();

    assert_eq!(db.revisions_since(map, db.checksum()).unwrap(), empty_ops());
}

#[test]
fn revisions_since_returns_everything_added_after_a_checksum() {
    let (mut db, map) = db_with_map();
    db.revise(map, 0, ops(vec![insert(1, 1, 1)])).unwrap();
    let before_r2 = db.checksum();
    db.revise(map, before_r2, ops(vec![insert(2, 2, 2)]))
        .unwrap();

    assert_eq!(
        db.revisions_since(map, before_r2).unwrap(),
        ops(vec![insert(2, 2, 2)])
    );
}

#[test]
fn revisions_since_an_unknown_checksum_returns_full_history() {
    let (mut db, map) = db_with_map();
    db.revise(map, 0, ops(vec![insert(1, 1, 1)])).unwrap();
    let before_r2 = db.checksum();
    db.revise(map, before_r2, ops(vec![insert(2, 2, 2)]))
        .unwrap();

    assert_eq!(
        db.revisions_since(map, 0).unwrap(),
        ops(vec![insert(1, 1, 1), insert(2, 2, 2)])
    );
}

#[test]
fn revisions_since_rejects_unknown_map() {
    let (db, _) = db_with_map();
    let missing = map_id();
    assert_eq!(
        db.revisions_since(missing, 0).unwrap_err(),
        ListMapError::InvalidListMapId(missing)
    );
}
