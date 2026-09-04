//! Unit tests for the CRDT listProperties module.

use super::*;
use crate::RawValue;

mod apply;
mod conflicts;
mod database;
mod operations;

type Key = String;
type Value = RawValue;

fn ops(edits: Vec<PropertiesEdit<Key, Value>>) -> PropertiesEditOperations<Key, Value> {
    let mut operations = PropertiesEditOperations::new();
    operations.extend(edits);
    operations
}

fn empty_ops() -> PropertiesEditOperations<Key, Value> { ops(vec![]) }

fn insert(key: &str, value: RawValue) -> PropertiesEdit<Key, Value> {
    PropertiesEdit::Insert(key.to_string(), value)
}

fn remove(key: &str) -> PropertiesEdit<Key, Value> { PropertiesEdit::Remove(key.to_string()) }

fn db() -> PropertiesDatabase<Key, Value> { PropertiesDatabase::new() }
