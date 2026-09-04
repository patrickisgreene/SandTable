use std::collections::BTreeMap;

use bevy::{ecs::system::SystemParam, prelude::*};
use smol_str::SmolStr;
use snd_app::core::{PendingPropertiesOps, WorkspaceHandle};
use snd_file::{RawValue, SndContents, properties::PropertiesEditOperations};

/// Applies a batch of `PropertiesEdit`s directly onto the currently loaded [`SndContents`]
/// asset's `properties` store in memory, mirroring [`GraphWriter`](super::GraphWriter) for the
/// `graph` store. Additionally folds the same ops into [`PendingPropertiesOps`] via
/// `PropertiesEditOperations::merge_into_self` -- unlike `graph`, `properties` keeps no revision
/// log, so there's nothing for a save to recover "what changed since the save baseline" from
/// later; the app has to remember it as edits land.
///
/// Nothing in the app calls this yet -- `properties` is currently only ever touched once, by
/// `load::asset::systems::spawn_asset::new_workspace` seeding a brand-new workspace directly, not
/// through this writer. It exists so that whenever a properties-editing UI is added, the pending
/// ops it needs to save correctly are tracked automatically rather than being a trap someone finds
/// later.
#[derive(SystemParam)]
pub struct PropertiesWriter<'w> {
    handle:  Res<'w, WorkspaceHandle>,
    files:   ResMut<'w, Assets<SndContents>>,
    pending: ResMut<'w, PendingPropertiesOps>,
}

impl PropertiesWriter<'_> {
    /// The properties store's current entries, for a caller that needs to diff against them
    /// before deciding what to [`apply`](Self::apply). Borrows through the same
    /// `ResMut<Assets<SndContents>>` [`apply`](Self::apply) writes through, so a caller can't hold
    /// this and mutate through a separate `Res<Assets<SndContents>>` param in the same system
    /// without conflicting -- read through this instead.
    pub fn current_entries(&self) -> Option<&BTreeMap<SmolStr, RawValue>> {
        self.files
            .get(&self.handle.0)
            .map(|file| file.properties.entries())
    }

    /// Returns whether the operation batch was applied. Callers that also update live resources
    /// can use this to avoid presenting an unpersisted state after a storage conflict.
    pub fn apply(&mut self, ops: PropertiesEditOperations<SmolStr, RawValue>) -> bool {
        let Some(mut file) = self.files.get_mut(&self.handle.0) else {
            warn!("PropertiesWriter::apply: workspace asset not loaded");
            return false;
        };
        let checksum = file.properties.checksum();
        if let Err(errors) = file.properties.apply(checksum, ops.clone()) {
            warn!("PropertiesWriter::apply failed: {errors:?}");
            return false;
        }

        let mut incoming = ops;
        let previous = std::mem::replace(&mut self.pending.0, PropertiesEditOperations::new());
        if let Err(err) = previous.merge_into_self(&mut incoming) {
            warn!("PropertiesWriter::apply: failed to fold into pending ops: {err:?}");
        }
        self.pending.0 = incoming;
        true
    }
}
