use std::{
    collections::BTreeMap,
    hash::{BuildHasher, Hash, Hasher},
};

use bevy::platform::hash::FixedState;
use chrono::Utc;
use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize};

use super::{
    DEFAULT_MAX_REVISION_COUNT, ListMapEdit, ListMapEditOperations, ListMapError, ListMapId,
    ListMapKey, ListMapRevision, ListMapRevisionId, ListMapState, ListMapValue,
};
use crate::RawValue;

type DatabaseResult<T, K, K2, V> = Result<T, ListMapError<K, K2, V>>;
type DatabaseResultMulti<T, K, K2, V> = Result<T, Vec<ListMapError<K, K2, V>>>;

#[derive(Debug, Default, Clone, Deref, DerefMut, Serialize, Deserialize)]
pub struct ListMapDatabase<K: ListMapKey, K2: ListMapKey, V: ListMapValue> {
    checksum: u64,
    #[deref]
    #[deref_mut]
    inner:    BTreeMap<ListMapId, Vec<ListMapRevision<K, K2, V>>>,
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> Hash for ListMapDatabase<K, K2, V> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Exclude the cached `checksum` field so recomputed checksums are
        // stable and `calculate_checksum` agrees with the stored value.
        self.inner.hash(state);
    }
}

impl<K: ListMapKey, K2: ListMapKey, V: ListMapValue> ListMapDatabase<K, K2, V> {
    pub fn new() -> ListMapDatabase<K, K2, V> {
        let inner: BTreeMap<ListMapId, Vec<ListMapRevision<K, K2, V>>> = Default::default();
        let checksum = FixedState::default().hash_one(&inner);
        ListMapDatabase { checksum, inner }
    }

    /// Fetch all the map ids for maps defined in this database.
    pub fn map_ids(&self) -> impl Iterator<Item = ListMapId> { self.keys().copied() }

    pub fn checksum(&self) -> u64 { self.checksum }

    pub fn calculate_checksum(&self) -> u64 { FixedState::default().hash_one(self) }

    pub fn revision_ids(
        &self,
        map: ListMapId,
    ) -> Result<impl Iterator<Item = ListMapRevisionId>, ListMapError<K, K2, V>> {
        self.get(&map)
            .ok_or(ListMapError::InvalidListMapId(map))
            .map(|x| x.iter().map(|x| x.id))
    }

    pub fn revisions(
        &self,
        map: ListMapId,
    ) -> Result<impl Iterator<Item = &ListMapRevision<K, K2, V>>, ListMapError<K, K2, V>> {
        self.get(&map)
            .ok_or(ListMapError::InvalidListMapId(map))
            .map(|x| x.iter())
    }

    pub fn current_revision(
        &self,
        map: ListMapId,
    ) -> DatabaseResult<&ListMapRevision<K, K2, V>, K, K2, V> {
        self.get(&map)
            .and_then(|x| x.iter().last())
            .ok_or(ListMapError::InvalidListMapId(map))
    }

    pub fn current_revision_id(
        &self,
        map: ListMapId,
    ) -> DatabaseResult<ListMapRevisionId, K, K2, V> {
        self.get(&map)
            .and_then(|x| x.iter().last().map(|x| x.id))
            .ok_or(ListMapError::InvalidListMapId(map))
    }

    pub fn revision(
        &self,
        map: ListMapId,
        revision: ListMapRevisionId,
    ) -> DatabaseResult<&ListMapRevision<K, K2, V>, K, K2, V> {
        self.get(&map)
            .ok_or(ListMapError::InvalidListMapId(map))
            .and_then(|rev_list| {
                rev_list
                    .iter()
                    .find(|rev| rev.id == revision)
                    .ok_or(ListMapError::InvalidRevisionId(revision))
            })
    }

    pub fn attribute<S: AsRef<str>>(&self, map: ListMapId, key: S) -> Option<&RawValue> {
        let revisions = self.get(&map)?;
        for rev in revisions.iter().rev() {
            for edit in rev.modifications.iter() {
                if edit.is_update_attribute()
                    && let Some((attr, value)) = edit.try_unwrap_update_attribute_ref()
                    && key.as_ref() == attr
                {
                    return Some(value);
                }
            }
        }
        None
    }

    /// Return the value most recently inserted for `(key, key2)`, or `None`
    /// if that entry was removed after its last insert or was never
    /// inserted.
    pub fn entry(&self, map: ListMapId, key: &K, key2: &K2) -> Option<&V> {
        let revisions = self.get(&map)?;
        for rev in revisions.iter().rev() {
            for edit in rev.modifications.iter() {
                match edit {
                    ListMapEdit::Remove(k, k2) if k == key && k2 == key2 => return None,
                    ListMapEdit::Insert(k, k2, value) if k == key && k2 == key2 => {
                        return Some(value);
                    },
                    _ => {},
                }
            }
        }
        None
    }

    /// Retrieve the max_revision_count attribute for the given map
    /// or else return DEFAULT_MAX_REVISION_COUNT.
    pub fn max_revision_count(&self, map: ListMapId) -> usize {
        self.attribute(map, "max_revision_count")
            .and_then(|value| value.bytes.as_slice().try_into().ok())
            .map(u32::from_le_bytes)
            .unwrap_or(DEFAULT_MAX_REVISION_COUNT) as usize
    }

    pub fn revision_state(
        &self,
        map: ListMapId,
        revision: ListMapRevisionId,
    ) -> DatabaseResultMulti<ListMapState<K, K2, V>, K, K2, V> {
        let revisions: Vec<_> = self.revisions(map).map_err(|x| vec![x; 1])?.collect();
        let revision_index = revisions
            .iter()
            .position(|x| x.id == revision)
            .ok_or(vec![ListMapError::InvalidRevisionId(revision)])?;

        let mut state = ListMapState::<K, K2, V>::default();
        for rev in revisions.iter().take(revision_index + 1) {
            state.apply(&rev.modifications)?;
        }

        Ok(state)
    }

    /// State after folding every revision so far, or the empty state if the
    /// map is registered but has no revisions yet. Unlike going through
    /// `current_revision_id`, a freshly-registered map with zero revisions
    /// isn't an error here — there's just nothing to fold, which `revise()`
    /// relies on to validate the very first revision it adds to a new map.
    pub fn current_revision_state(
        &self,
        map: ListMapId,
    ) -> DatabaseResultMulti<ListMapState<K, K2, V>, K, K2, V> {
        let revisions = self.revisions(map).map_err(|x| vec![x; 1])?;

        let mut state = ListMapState::<K, K2, V>::default();
        for rev in revisions {
            state.apply(&rev.modifications)?;
        }

        Ok(state)
    }

    pub(crate) fn map_revisions_mut(
        &mut self,
        map: ListMapId,
    ) -> DatabaseResult<&mut Vec<ListMapRevision<K, K2, V>>, K, K2, V> {
        self.get_mut(&map)
            .ok_or(ListMapError::InvalidListMapId(map))
    }

    /// Every modification recorded after the revision whose `checksum_after`
    /// matches `checksum`, concatenated in revision order. If no revision
    /// matches (the caller's view predates every revision we have, or the
    /// map was reset), every revision is treated as "since" -- the same
    /// fallback `revise` uses when scoping conflict detection.
    pub fn revisions_since(
        &self,
        map: ListMapId,
        checksum: u64,
    ) -> Result<ListMapEditOperations<K, K2, V>, ListMapError<K, K2, V>> {
        let map_revisions = self.get(&map).ok_or(ListMapError::InvalidListMapId(map))?;

        let boundary = map_revisions
            .iter()
            .rposition(|rev| rev.checksum_after == checksum)
            .map(|index| index + 1)
            .unwrap_or(0);

        let mut ops = ListMapEditOperations::<K, K2, V>::new();
        for rev in map_revisions.iter().skip(boundary) {
            ops.extend(rev.modifications.iter().cloned());
        }

        Ok(ops)
    }

    pub fn revise(
        &mut self,
        map: ListMapId,
        db_checksum: u64,
        operations: ListMapEditOperations<K, K2, V>,
    ) -> Result<ListMapRevisionId, Vec<ListMapError<K, K2, V>>> {
        // Identify wether the database has changed since we've last seen it.
        let db_modified = db_checksum != self.checksum;

        // Get max revision count from the revised options first else check the initial options
        // and return MAX_REVISION_COUNT if neither one is set.
        let max_revision_count = operations
            .attribute("max_revision_count")
            .and_then(|x| x.bytes.as_slice().try_into().ok())
            .map(|bytes| u32::from_le_bytes(bytes) as usize)
            .unwrap_or(self.max_revision_count(map));

        let id = ListMapRevisionId::new_v4();

        if db_modified {
            let remote = self
                .revisions_since(map, db_checksum)
                .map_err(|x| vec![x; 1])?;
            let conflicts = operations.conflicts_with(&remote);

            if !conflicts.is_empty() {
                return Err(vec![ListMapError::Conflict(conflicts)]);
            }
        }

        // Add the new revision
        let previous_checksum = self.checksum;
        {
            let map_revisions = self.map_revisions_mut(map).map_err(|x| vec![x; 1])?;

            map_revisions.push(ListMapRevision::<K, K2, V> {
                id,
                datetime: Utc::now(),
                modifications: operations,
                checksum_after: previous_checksum,
            });

            // If weve reached the max number of revisions perform a merge.
            while map_revisions.len() > max_revision_count {
                let first_leaf = map_revisions.remove(0).modifications;
                let second_leaf = &mut map_revisions[0];

                first_leaf
                    .merge_into_self(&mut second_leaf.modifications)
                    .map_err(|x| vec![x; 1])?;
            }
        }

        // Record the database checksum as of this revision so future conflict
        // detection can scope to the revisions added since a caller's view.
        let checksum = self.calculate_checksum();
        if let Some(last) = self
            .map_revisions_mut(map)
            .map_err(|x| vec![x; 1])?
            .last_mut()
        {
            last.checksum_after = checksum;
        }
        self.checksum = checksum;

        Ok(id)
    }
}
