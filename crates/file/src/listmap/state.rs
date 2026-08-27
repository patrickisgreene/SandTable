use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use super::{ListMapEditOperations, ListMapError, ListMapKey, ListMapValue};
use crate::SndData;

#[derive(Debug, PartialEq, Clone, Hash, Serialize, Deserialize)]
pub struct ListMapState<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    pub entries:    BTreeMap<K, BTreeMap<K2, V>>,
    pub attributes: BTreeMap<SmolStr, SndData>,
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
}
