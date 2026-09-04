use std::hash::{BuildHasher, Hash};

use bevy::platform::hash::FixedState;
use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize};

use super::{ListMapConflict, ListMapEdit, ListMapError, ListMapKey, ListMapValue};
use crate::RawValue;

#[derive(
    Debug,
    PartialEq,
    Clone,
    Hash,
    Default,
    DerefMut,
    Deref,
    Serialize,
    Deserialize
)]
pub struct ListMapEditOperations<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    inner: Vec<ListMapEdit<K, K2, V>>,
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> ListMapEditOperations<K, K2, V> {
    /// Create an empty operation set without requiring `K`/`V` to implement
    /// `Default` (unlike the derived `Default` impl).
    pub fn new() -> Self { Self { inner: Vec::new() } }

    pub fn checksum(&self) -> u64 { FixedState::default().hash_one(self) }

    pub fn attribute<S: AsRef<str>>(&self, attribute: S) -> Option<&RawValue> {
        for op in self.iter() {
            if let ListMapEdit::UpdateAttribute(key, value) = op
                && key == attribute.as_ref()
            {
                return Some(value);
            }
        }
        None
    }

    pub fn merge_into_self(mut self, second: &mut Self) -> Result<(), ListMapError<K, K2, V>> {
        for tag in second.iter() {
            match &tag {
                // If the attribute is updated in the new buffer. Then there is no use waisting space in the old buffer.
                // any Prior Update can be deleted.
                ListMapEdit::DeleteAttribute(attr) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        if let ListMapEdit::UpdateAttribute(name, _) = x
                            && attr == name
                        {
                            to_remove.push(dex);
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                // If we have updated the attribute value. there is no need to store any old delete/updates from previous versions.
                ListMapEdit::UpdateAttribute(name, _) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        match x {
                            ListMapEdit::DeleteAttribute(attr)
                            | ListMapEdit::UpdateAttribute(attr, _)
                                if name == attr =>
                            {
                                to_remove.push(dex);
                            },
                            _ => {},
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                ListMapEdit::Remove(key, key2) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        if let ListMapEdit::Insert(inserted, inserted_key2, _) = x
                            && key == inserted
                            && key2 == inserted_key2
                        {
                            to_remove.push(dex);
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                ListMapEdit::Insert(key, key2, _) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        match x {
                            ListMapEdit::Remove(removed, removed_key2)
                            | ListMapEdit::Insert(removed, removed_key2, _)
                                if key == removed && key2 == removed_key2 =>
                            {
                                to_remove.push(dex);
                            },
                            _ => {},
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
            }
        }

        self.inner.extend(std::mem::take(&mut second.inner));
        second.inner = self.inner;

        Ok(())
    }

    /// Detect conflicts between this operation set (e.g. a submitted revision)
    /// and a remote operation set. A conflict occurs when both sets target the
    /// same resource — entry key or attribute key — with incompatible effects.
    /// Values are reported in submission order: the first payload is from
    /// `self`, the second from `remote`.
    pub fn conflicts_with(&self, remote: &Self) -> Vec<ListMapConflict<K, K2, V>> {
        let mut conflicts = vec![];
        for local in self.iter() {
            for remote_op in remote.iter() {
                if let Some(conflict) = detect_conflict(local, remote_op) {
                    conflicts.push(conflict);
                }
            }
        }
        conflicts
    }
}

fn detect_conflict<K: ListMapKey, K2: ListMapKey, V: ListMapValue>(
    local: &ListMapEdit<K, K2, V>,
    remote: &ListMapEdit<K, K2, V>,
) -> Option<ListMapConflict<K, K2, V>> {
    use ListMapEdit::*;

    match (local, remote) {
        // Entries — scoped to the same (map key, entry key) pair, so two
        // edits under the same map key but different entry keys never
        // conflict with each other. This is the whole point of splitting
        // entries out with their own key: a change to one entry no longer
        // forces the entire map key to be resent/reconciled.
        (Insert(k1, e1, v1), Insert(k2, e2, v2)) if k1 == k2 && e1 == e2 && v1 != v2 => Some(
            ListMapConflict::EntryModified(k1.clone(), e1.clone(), v1.clone(), v2.clone()),
        ),
        (Insert(k, e, v), Remove(other, other_e)) if k == other && e == other_e => Some(
            ListMapConflict::EntryRemoved(k.clone(), e.clone(), v.clone()),
        ),
        (Remove(other, other_e), Insert(k, e, v)) if k == other && e == other_e => Some(
            ListMapConflict::EntryRemoved(k.clone(), e.clone(), v.clone()),
        ),
        (Remove(..), Remove(..)) => None,

        // Attributes.
        (UpdateAttribute(k1, v1), UpdateAttribute(k2, v2)) if k1 == k2 && v1 != v2 => Some(
            ListMapConflict::AttributeModified(k1.clone(), v1.clone(), v2.clone()),
        ),
        (UpdateAttribute(k, v), DeleteAttribute(other)) if k == other => {
            Some(ListMapConflict::AttributeDeleted(k.clone(), v.clone()))
        },
        (DeleteAttribute(other), UpdateAttribute(k, v)) if k == other => {
            Some(ListMapConflict::AttributeDeleted(k.clone(), v.clone()))
        },
        (DeleteAttribute(_), DeleteAttribute(_)) => None,

        _ => None,
    }
}
