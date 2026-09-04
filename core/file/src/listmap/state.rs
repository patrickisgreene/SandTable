use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use super::{ListMapEditOperations, ListMapError, ListMapKey, ListMapValue};
use crate::RawValue;

#[derive(Debug, PartialEq, Clone, Hash, Serialize, Deserialize)]
pub struct ListMapState<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    pub entries:    BTreeMap<K, BTreeMap<K2, V>>,
    pub attributes: BTreeMap<SmolStr, RawValue>,
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> Default for ListMapState<K, K2, V> {
    fn default() -> Self {
        Self {
            entries:    Default::default(),
            attributes: Default::default(),
        }
    }
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> ListMapState<K, K2, V> {
    pub fn apply(
        &mut self,
        operations: &ListMapEditOperations<K, K2, V>,
    ) -> Result<(), Vec<ListMapError<K, K2, V>>> {
        for operation in operations.iter() {
            match operation {
                super::ListMapEdit::DeleteAttribute(attribute) => {
                    self.attributes.remove(attribute);
                },
                super::ListMapEdit::UpdateAttribute(attribute, value) => {
                    self.attributes.insert(attribute.clone(), value.clone());
                },
                super::ListMapEdit::Insert(key, key2, value) => {
                    self.entries
                        .entry(key.clone())
                        .or_default()
                        .insert(key2.clone(), value.clone());
                },
                super::ListMapEdit::Remove(key, key2) => {
                    if let Some(entry) = self.entries.get_mut(key) {
                        entry.remove(key2);
                        if entry.is_empty() {
                            self.entries.remove(key);
                        }
                    }
                },
            }
        }

        Ok(())
    }

    /// Reconstructs the current state as an operation batch that would reproduce it from an
    /// empty state -- mirrors `properties::PropertiesState::as_operations`'s own doc comment;
    /// used the same way here to seed a single synthetic revision from a `Snapshot` line
    /// (`oplog`) rather than replaying full history.
    pub fn as_operations(&self) -> ListMapEditOperations<K, K2, V> {
        let mut operations = ListMapEditOperations::new();
        for (key, entries) in &self.entries {
            for (key2, value) in entries {
                operations.push(super::ListMapEdit::Insert(
                    key.clone(),
                    key2.clone(),
                    value.clone(),
                ));
            }
        }
        for (key, value) in &self.attributes {
            operations.push(super::ListMapEdit::UpdateAttribute(
                key.clone(),
                value.clone(),
            ));
        }
        operations
    }

    /// Computes the op batch that, applied to `self` (the current state), transforms it into
    /// `target` (e.g. an earlier revision's state) -- see `graph::GraphState::diff`'s doc comment
    /// for the same rationale (compensating restore, not minimal). No ordering dependencies here
    /// -- unlike `GraphState`, entries never reference each other.
    pub fn diff(&self, target: &ListMapState<K, K2, V>) -> ListMapEditOperations<K, K2, V> {
        let mut ops = ListMapEditOperations::new();

        for (key, entries) in &target.entries {
            for (key2, value) in entries {
                let current = self.entries.get(key).and_then(|e| e.get(key2));
                if current != Some(value) {
                    ops.push(super::ListMapEdit::Insert(
                        key.clone(),
                        key2.clone(),
                        value.clone(),
                    ));
                }
            }
        }
        for (key, entries) in &self.entries {
            for key2 in entries.keys() {
                let target_has = target
                    .entries
                    .get(key)
                    .map(|e| e.contains_key(key2))
                    .unwrap_or(false);
                if !target_has {
                    ops.push(super::ListMapEdit::Remove(key.clone(), key2.clone()));
                }
            }
        }

        for (key, value) in &target.attributes {
            if self.attributes.get(key) != Some(value) {
                ops.push(super::ListMapEdit::UpdateAttribute(
                    key.clone(),
                    value.clone(),
                ));
            }
        }
        for key in self.attributes.keys() {
            if !target.attributes.contains_key(key) {
                ops.push(super::ListMapEdit::DeleteAttribute(key.clone()));
            }
        }

        ops
    }
}
