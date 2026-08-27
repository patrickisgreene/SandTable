use std::ops::DerefMut;

use bevy::{ecs::system::SystemParam, prelude::*};
use smol_str::SmolStr;
use snd_file::{
    RecordId, SndContents, SndData,
    listmap::{ListMapDatabase, ListMapEditOperations},
};

use crate::app::core::WorkspaceHandle;

/// Applies a batch of `ListMapEdit`s directly onto the currently loaded [`SndContents`] asset's
/// `profiles` store in memory, mirroring [`GraphWriter`](super::GraphWriter) for the `graph`
/// store. Unlike `properties`, `profiles` keeps its own CRDT revision log per profile (the same
/// `ListMapDatabase` machinery `themes`/`executions` use) -- every call here lands as one new
/// revision, visible in `widgets::profile_panel`'s Revisions tab.
#[derive(SystemParam)]
pub struct ProfileWriter<'w> {
    handle: Res<'w, WorkspaceHandle>,
    files:  ResMut<'w, Assets<SndContents>>,
}

impl ProfileWriter<'_> {
    /// Applies `ops` to `profile`'s attribute map. Silently drops them (with a `warn!`) if the
    /// workspace asset isn't loaded -- a startup-ordering state rather than a user-facing error.
    pub fn revise(
        &mut self,
        profile: RecordId,
        ops: ListMapEditOperations<RecordId, SmolStr, SndData>,
    ) {
        let Some(mut file) = self.files.get_mut(&self.handle.0) else {
            warn!("ProfileWriter::revise: workspace asset not loaded");
            return;
        };
        // "Create on first use", matching `GraphWriter::revise_graph` -- `ListMapDatabase::revise`
        // itself errors on an unregistered map id (`InvalidListMapId`) rather than creating one.
        // `ListMapDatabase` -- unlike `GraphDatabase` -- has its own inherent `entry(map, key,
        // key2)` read accessor that shadows its `Deref<Target = BTreeMap<..>>`'s `entry`, so the
        // `BTreeMap` one has to be reached explicitly via `DerefMut`.
        let profiles: &mut ListMapDatabase<RecordId, SmolStr, SndData> = &mut file.profiles;
        profiles.deref_mut().entry(profile).or_default();
        let checksum = profiles.checksum();
        if let Err(errors) = profiles.revise(profile, checksum, ops) {
            warn!("ProfileWriter::revise failed: {errors:?}");
        }
    }
}
