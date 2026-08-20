use std::hash::{BuildHasher, Hash};

use bevy::platform::hash::FixedState;
use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize};

use super::{PropertiesConflict, PropertiesEdit, PropertiesError, PropertiesKey, PropertiesValue};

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
pub struct PropertiesEditOperations<K: PropertiesKey, V: PropertiesValue> {
    inner: Vec<PropertiesEdit<K, V>>,
}

impl<K: PropertiesKey, V: PropertiesValue> PropertiesEditOperations<K, V> {
    /// Create an empty operation set without requiring `K`/`V` to implement
    /// `Default` (unlike the derived `Default` impl).
    pub fn new() -> Self { Self { inner: Vec::new() } }

    pub fn checksum(&self) -> u64 { FixedState::default().hash_one(self) }

    pub fn merge_into_self(mut self, second: &mut Self) -> Result<(), PropertiesError<K, V>> {
        for tag in second.iter() {
            match &tag {
                // If the key is removed in the new buffer. Then we can remove any Insert from the old buffer.
                PropertiesEdit::Remove(key) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        if let PropertiesEdit::Insert(inserted, _) = x
                            && key == inserted
                        {
                            to_remove.push(dex);
                        }
                    }
                    for dex in to_remove.into_iter().rev() {
                        self.remove(dex);
                    }
                },
                // If we have inserted a value for the key. there is no need to store any old Insert/Remove for it.
                PropertiesEdit::Insert(key, _) => {
                    let mut to_remove = vec![];
                    for (dex, x) in self.iter().enumerate() {
                        match x {
                            PropertiesEdit::Remove(removed)
                            | PropertiesEdit::Insert(removed, _)
                                if key == removed =>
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
    pub fn conflicts_with(&self, remote: &Self) -> Vec<PropertiesConflict<K, V>> {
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

fn detect_conflict<K: PropertiesKey, V: PropertiesValue>(
    local: &PropertiesEdit<K, V>,
    remote: &PropertiesEdit<K, V>,
) -> Option<PropertiesConflict<K, V>> {
    use PropertiesEdit::*;

    match (local, remote) {
        // Entries.
        (Insert(k1, v1), Insert(k2, v2)) if k1 == k2 && v1 != v2 => Some(
            PropertiesConflict::EntryModified(k1.clone(), v1.clone(), v2.clone()),
        ),
        (Insert(k, v), Remove(other)) if k == other => {
            Some(PropertiesConflict::EntryRemoved(k.clone(), v.clone()))
        },
        (Remove(other), Insert(k, v)) if k == other => {
            Some(PropertiesConflict::EntryRemoved(k.clone(), v.clone()))
        },
        (Remove(_), Remove(_)) => None,

        _ => None,
    }
}
