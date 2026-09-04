use derive_more::{IsVariant, TryUnwrap, Unwrap};
use serde::{Deserialize, Serialize};

use super::{PropertiesKey, PropertiesValue};

#[derive(
    Debug,
    PartialEq,
    Clone,
    Hash,
    Serialize,
    Deserialize,
    TryUnwrap,
    Unwrap,
    IsVariant
)]
pub enum PropertiesEdit<K: PropertiesKey, V: PropertiesValue> {
    Insert(K, V),
    Remove(K),
}

impl<K: PropertiesKey, V: PropertiesValue> PropertiesEdit<K, V> {
    pub fn try_unwrap_insert_ref(&self) -> Option<(&K, &V)> {
        match self {
            PropertiesEdit::Insert(key, value) => Some((key, value)),
            _ => None,
        }
    }

    pub fn try_unwrap_remove_ref(&self) -> Option<&K> {
        match self {
            PropertiesEdit::Remove(key) => Some(key),
            _ => None,
        }
    }
}
