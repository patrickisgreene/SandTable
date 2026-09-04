use std::collections::BTreeMap;

use bevy::{ecs::system::SystemParam, prelude::*};
use smol_str::SmolStr;
use snd_app::core::{PendingVariablesOps, WorkspaceHandle};
use snd_file::{RawValue, SndContents, properties::PropertiesEditOperations};

#[derive(SystemParam)]
pub struct VariablesWriter<'w> {
    handle:  Res<'w, WorkspaceHandle>,
    files:   ResMut<'w, Assets<SndContents>>,
    pending: ResMut<'w, PendingVariablesOps>,
}

impl VariablesWriter<'_> {
    pub fn current_entries(&self) -> Option<&BTreeMap<SmolStr, RawValue>> {
        self.files
            .get(&self.handle.0)
            .map(|file| file.variables.entries())
    }

    pub fn apply(&mut self, ops: PropertiesEditOperations<SmolStr, RawValue>) -> bool {
        let Some(mut file) = self.files.get_mut(&self.handle.0) else {
            return false;
        };
        let checksum = file.variables.checksum();
        if let Err(errors) = file.variables.apply(checksum, ops.clone()) {
            warn!("VariablesWriter::apply failed: {errors:?}");
            return false;
        }
        let mut incoming = ops;
        let previous = std::mem::replace(&mut self.pending.0, PropertiesEditOperations::new());
        if let Err(error) = previous.merge_into_self(&mut incoming) {
            warn!("VariablesWriter::apply: failed to fold pending ops: {error:?}");
        }
        self.pending.0 = incoming;
        true
    }
}
