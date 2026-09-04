use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    PropertiesEdit, PropertiesEditOperations, PropertiesError, PropertiesKey, PropertiesValue,
};

#[derive(Debug, PartialEq, Clone, Hash, Serialize, Deserialize)]
pub struct PropertiesState<K: PropertiesKey, V: PropertiesValue> {
    pub entries: BTreeMap<K, V>,
}

impl<K: PropertiesKey, V: PropertiesValue> Default for PropertiesState<K, V> {
    fn default() -> Self {
        Self {
            entries: Default::default(),
        }
    }
}

impl<K: PropertiesKey, V: PropertiesValue> PropertiesState<K, V> {
    pub fn apply(
        &mut self,
        operations: &PropertiesEditOperations<K, V>,
    ) -> Result<(), Vec<PropertiesError<K, V>>> {
        for operation in operations.iter() {
            match operation {
                super::PropertiesEdit::Insert(key, value) => {
                    self.entries.insert(key.clone(), value.clone());
                },
                super::PropertiesEdit::Remove(key) => {
                    self.entries.remove(key);
                },
            }
        }

        Ok(())
    }

    /// Reconstruct the current state as an operation batch that would
    /// reproduce it from an empty state. Used to detect conflicts between a
    /// submitted revision and the stored state without keeping history.
    pub fn as_operations(&self) -> PropertiesEditOperations<K, V> {
        let mut operations = PropertiesEditOperations::new();
        for (key, value) in self.entries.iter() {
            operations.push(PropertiesEdit::Insert(key.clone(), value.clone()));
        }
        operations
    }

    /// Computes the op batch that, applied to `self` (the current state), transforms it into
    /// `target` (e.g. an earlier revision's state) -- see `graph::GraphState::diff`'s doc comment
    /// for the same rationale (compensating restore, not minimal).
    pub fn diff(&self, target: &PropertiesState<K, V>) -> PropertiesEditOperations<K, V> {
        let mut ops = PropertiesEditOperations::new();

        for (key, value) in &target.entries {
            if self.entries.get(key) != Some(value) {
                ops.push(PropertiesEdit::Insert(key.clone(), value.clone()));
            }
        }
        for key in self.entries.keys() {
            if !target.entries.contains_key(key) {
                ops.push(PropertiesEdit::Remove(key.clone()));
            }
        }

        ops
    }
}
