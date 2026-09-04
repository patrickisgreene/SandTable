//! Unit tests for the CRDT map module.

use chrono::Utc;

use super::*;
use crate::RawValue;

mod apply;
mod conflicts;
mod database;
mod operations;

type Key = usize;
type Value = u8;

fn ops(edits: Vec<ListMapEdit<Key, Key, Value>>) -> ListMapEditOperations<Key, Key, Value> {
    let mut operations = ListMapEditOperations::default();
    operations.extend(edits);
    operations
}

fn empty_ops() -> ListMapEditOperations<Key, Key, Value> { ops(vec![]) }

fn map_id() -> ListMapId { ListMapId::new_v4() }

fn revision_id() -> ListMapRevisionId { ListMapRevisionId::new_v4() }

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

fn db_with_map() -> (ListMapDatabase<Key, Key, Value>, ListMapId) {
    let mut db = ListMapDatabase::default();
    let map = map_id();
    db.insert(map, vec![]);
    (db, map)
}

fn seed_revision(
    db: &mut ListMapDatabase<Key, Key, Value>,
    map: ListMapId,
    edits: Vec<ListMapEdit<Key, Key, Value>>,
) -> ListMapRevisionId {
    let id = revision_id();
    let mut modifications = ListMapEditOperations::<Key, Key, Value>::default();
    modifications.extend(edits);
    {
        let revisions = db.map_revisions_mut(map).unwrap();
        revisions.push(ListMapRevision {
            id,
            datetime: Utc::now(),
            modifications,
            checksum_after: 0,
        });
    }
    let checksum = db.calculate_checksum();
    db.map_revisions_mut(map)
        .unwrap()
        .last_mut()
        .unwrap()
        .checksum_after = checksum;
    id
}
