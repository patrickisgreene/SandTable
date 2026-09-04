use derive_more::{IsVariant, TryUnwrap, Unwrap};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use super::{ListMapKey, ListMapValue};
use crate::RawValue;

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
pub enum ListMapEdit<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    Insert(K, K2, V),
    Remove(K, K2),
    DeleteAttribute(SmolStr),
    UpdateAttribute(SmolStr, RawValue),
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> ListMapEdit<K, K2, V> {
    pub fn try_unwrap_insert_ref(&self) -> Option<(&K, &K2, &V)> {
        match self {
            ListMapEdit::Insert(key, key2, value) => Some((key, key2, value)),
            _ => None,
        }
    }

    pub fn try_unwrap_remove_ref(&self) -> Option<(&K, &K2)> {
        match self {
            ListMapEdit::Remove(key, key2) => Some((key, key2)),
            _ => None,
        }
    }

    pub fn try_unwrap_delete_attribute_ref(&self) -> Option<&str> {
        match self {
            ListMapEdit::DeleteAttribute(data) => Some(data),
            _ => None,
        }
    }

    pub fn try_unwrap_update_attribute_ref(&self) -> Option<(&str, &RawValue)> {
        match self {
            ListMapEdit::UpdateAttribute(key, data) => Some((key, data)),
            _ => None,
        }
    }
}
